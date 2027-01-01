use std::sync::{Arc, Mutex};

use axum::{
    Json,
    extract::{
        Path, State as RouteState,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use tokio::sync::{OwnedSemaphorePermit, watch};

use super::{Job, Problem, Result, State, blocking};

pub(in crate::api::v2) struct LiveRun {
    frames: Mutex<Frames>,
    progress: watch::Sender<()>,
}

#[derive(Default)]
struct Frames {
    messages: Vec<String>,
    finished: bool,
    failed: bool,
}

impl LiveRun {
    fn new() -> Self {
        Self {
            frames: Mutex::default(),
            progress: watch::channel(()).0,
        }
    }

    fn send(&self, message: Value) {
        self.frames
            .lock()
            .expect("stream buffer")
            .messages
            .push(message.to_string());
        self.progress.send_replace(());
    }

    fn finish(&self, result: Result<Value>) {
        {
            let mut frames = self.frames.lock().expect("stream buffer");
            match result {
                Ok(result) => frames.messages.push(terminal_message(&result).to_string()),
                Err(error) => {
                    tracing::error!(?error, "échec de publication du transitoire");
                    frames.failed = true;
                }
            }
            frames.finished = true;
        }
        self.progress.send_replace(());
    }

    async fn relay(&self, mut socket: WebSocket) {
        let mut progress = self.progress.subscribe();
        let mut sent = 0;
        loop {
            let (pending, finished, failed) = {
                let frames = self.frames.lock().expect("stream buffer");
                (
                    frames.messages[sent..].to_vec(),
                    frames.finished,
                    frames.failed,
                )
            };
            for message in pending {
                if socket.send(Message::Text(message.into())).await.is_err() {
                    return;
                }
                sent += 1;
            }
            if finished {
                close(&mut socket, failed).await;
                return;
            }
            tokio::select! {
                _ = progress.changed() => {}
                received = socket.recv() => {
                    match received {
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return,
                        _ => {}
                    }
                }
            }
        }
    }
}

pub(super) fn launch(state: State, job: Job, permit: OwnedSemaphorePermit) -> Result<Response> {
    let run_id = job.run_id.clone();
    let mut ticket = job.header("accepted");
    ticket["stream_path"] = json!(format!("/api/v2/runs/{run_id}/stream"));
    let live = Arc::new(LiveRun::new());
    state
        .transient_streams
        .write()
        .map_err(Problem::internal)?
        .insert(run_id.clone(), Arc::clone(&live));
    tokio::spawn(async move {
        let worker = Arc::clone(&live);
        let publisher = Arc::clone(&state);
        let result = blocking(move || {
            let _permit = permit;
            let (run, snapshot) = job.integrate(|step| {
                worker.send(accepted_message(job.header("step_accepted"), step))
            })?;
            publisher
                .publish_transient(run, snapshot)
                .map(|published| published.value)
        })
        .await;
        live.finish(result);
        if let Ok(mut active) = state.transient_streams.write() {
            active.remove(&run_id);
        }
    });
    Ok((StatusCode::ACCEPTED, Json(ticket)).into_response())
}

pub(in crate::api::v2) async fn open(
    RouteState(state): RouteState<State>,
    Path(run_id): Path<String>,
    upgrade: WebSocketUpgrade,
) -> Result<Response> {
    let live = state
        .transient_streams
        .read()
        .map_err(Problem::internal)?
        .get(&run_id)
        .cloned();
    if let Some(live) = live {
        return Ok(upgrade.on_upgrade(move |socket| async move { live.relay(socket).await }));
    }
    let archive = blocking(move || {
        let record = state
            .repository
            .v2_run(&run_id)
            .map_err(Problem::internal)?
            .filter(|record| record.study_kind == "transient")
            .ok_or_else(|| Problem::not_found("run_id", &run_id))?;
        serde_json::from_str::<Value>(&record.result_json).map_err(Problem::internal)
    })
    .await?;
    Ok(upgrade.on_upgrade(move |socket| replay(socket, archive)))
}

async fn replay(mut socket: WebSocket, archive: Value) {
    if let Some(steps) = archive["accepted_steps"].as_array() {
        let header = header_from_result(&archive, json!("step_accepted"));
        for step in steps {
            if socket
                .send(Message::Text(
                    accepted_message(header.clone(), step).to_string().into(),
                ))
                .await
                .is_err()
            {
                return;
            }
        }
    }
    if socket
        .send(Message::Text(terminal_message(&archive).to_string().into()))
        .await
        .is_ok()
    {
        close(&mut socket, false).await;
    }
}

fn header_from_result(result: &Value, status: Value) -> Value {
    json!({
        "run_id": result["run_id"], "status": status,
        "model_stamp": result["model_stamp"], "units": result["units"]
    })
}

fn accepted_message(mut header: Value, step: &Value) -> Value {
    header["step"] = step.clone();
    header
}

fn terminal_message(result: &Value) -> Value {
    let mut message = header_from_result(result, result["status"].clone());
    // Older archives published every step and stored no separate progress counters.
    let steps = result["accepted_steps"].as_array();
    message["last_accepted_time_s"] =
        result
            .get("last_accepted_time_s")
            .cloned()
            .unwrap_or_else(|| {
                steps
                    .and_then(|s| s.last())
                    .map_or(Value::Null, |step| step["time_s"].clone())
            });
    message["accepted_step_count"] = result
        .get("accepted_step_count")
        .cloned()
        .unwrap_or_else(|| json!(steps.map_or(0, Vec::len)));
    if let Some(reason) = result.get("reason") {
        message["reason"] = reason.clone();
    }
    for field in [
        "summary",
        "initial_equilibrium",
        "events",
        "conditional_monitoring",
        "delivery_audit",
        "refined_parcels",
        "transport_cost",
    ] {
        if let Some(value) = result.get(field) {
            message[field] = value.clone();
        }
    }
    message
}

async fn close(socket: &mut WebSocket, failed: bool) {
    let (code, reason) = if failed {
        (1011, "échec de publication")
    } else {
        (1000, "")
    };
    let _ = socket
        .send(Message::Close(Some(CloseFrame {
            code,
            reason: reason.into(),
        })))
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_and_replayed_terminals_preserve_the_same_summary_and_monitoring() {
        let result = json!({
            "status": "ill_posed",
            "reason": "step too short",
            "accepted_steps": [],
            "accepted_step_count": 3,
            "last_accepted_time_s": 4.0,
            "summary": {"requested_end_s": 6.0, "last_accepted_time_s": 4.0, "accepted_steps": 3},
            "initial_equilibrium": {
                "is_equilibrium": false,
                "scaled_residual": 0.01,
                "relative_mass_imbalance": 0.0,
                "max_relative_pressure_mismatch": 0.02,
                "max_relative_density_mismatch": 0.0
            },
            "refined_parcels": {"pipes": ["p"], "subdivisions": 3},
            "delivery_audit": {"duration_s": 4.0, "deliveries": {}},
            "transport_cost": {"status": "unavailable", "rule": "source_mass_v1", "reason": "incomplete_horizon"},
            "conditional_monitoring": {
                "status": "unresolved", "unresolved_intervals": [{
                    "event_id": "brief", "start_time_s": 1.0, "end_time_s": 4.0,
                    "reason": "interior_witness"
                }]
            },
            "events": [{
                "event_id": "low", "trigger_time_s": 4.0, "bracket_start_s": 1.0,
                "tolerance_met": false, "action_time_s": 4.0, "trigger_value": 4.3e6
            }]
        });
        let replayed = terminal_message(&result);
        let live = LiveRun::new();
        live.finish(Ok(result.clone()));
        let frames = live.frames.lock().unwrap();
        assert!(frames.finished);
        let terminal: Value = serde_json::from_str(&frames.messages[0]).unwrap();
        assert_eq!(terminal, replayed);
        assert_eq!(terminal["summary"], result["summary"]);
        assert_eq!(
            terminal["initial_equilibrium"],
            result["initial_equilibrium"]
        );
        assert_eq!(terminal["refined_parcels"], result["refined_parcels"]);
        assert_eq!(terminal["delivery_audit"], result["delivery_audit"]);
        assert_eq!(terminal["transport_cost"], result["transport_cost"]);
        assert_eq!(terminal["events"], result["events"]);
        assert_eq!(
            terminal["conditional_monitoring"],
            result["conditional_monitoring"]
        );
    }

    #[test]
    fn legacy_stream_progress_comes_from_the_archived_steps() {
        let result = json!({"accepted_steps": [{"time_s": 10}, {"time_s": 20}]});
        let terminal = terminal_message(&result);
        assert_eq!(terminal["last_accepted_time_s"], 20);
        assert_eq!(terminal["accepted_step_count"], 2);
        assert!(terminal.get("summary").is_none());
        assert!(terminal.get("initial_equilibrium").is_none());
        assert!(terminal.get("conditional_monitoring").is_none());

        let empty = terminal_message(&json!({"accepted_steps": []}));
        assert!(empty["last_accepted_time_s"].is_null());
        assert_eq!(empty["accepted_step_count"], 0);
    }
}
