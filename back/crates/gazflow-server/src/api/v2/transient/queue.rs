//! Durable, idempotent transient campaigns. A cold recovery reconstructs the
//! controller and transport history by re-executing the verified prefix.
use super::{
    Arc, CalendarOrigin, Job, Json, JsonRejection, NetworkDocument, Problem, Result, RouteState,
    State, TransientInput, Value, blocking, json, step_frame,
};
use crate::store::{Claim, ScenarioRepo};
use axum::{
    extract::{Path, Query},
    http::StatusCode,
};
use gazflow_core::{network::Network, result::Fingerprint};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

const BLOCK: usize = 16;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api::v2) struct Submission {
    id: String,
    expected_network_sha256: Option<Fingerprint>,
    request: super::TransientRequest,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frozen {
    binary_sha256: String,
    network_id: String,
    network: Arc<Network>,
    calendar_origin: Option<CalendarOrigin>,
    study: TransientInput,
}

fn binary() -> Result<&'static str> {
    super::super::study_archive::binary_digest()
        .ok_or_else(|| Problem::internal("empreinte binaire indisponible"))
}
fn known(id: &str, record: anyhow::Result<Option<Value>>) -> Result<Json<Value>> {
    record
        .map_err(Problem::internal)?
        .map(Json)
        .ok_or_else(|| Problem::not_found("id", id))
}

pub(in crate::api::v2) async fn submit(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<Submission>, JsonRejection>,
) -> Result<(StatusCode, Json<Value>)> {
    let begin = std::time::Instant::now();
    let Json(Submission {
        id,
        expected_network_sha256,
        request,
    }) = request?;
    let super::TransientRequest {
        network_id,
        calendar_origin,
        input: study,
        delivery,
    } = request;
    if !matches!(delivery, super::Delivery::Batch) {
        return Err(Problem::input(
            "request.delivery",
            "la file durable accepte les études batch",
        ));
    }
    if !(1..=80).contains(&id.len())
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(Problem::input(
            "id",
            "identifiant de 1 à 80 caractères alphanumériques ASCII, tiret ou souligné",
        ));
    }
    if let Some(origin) = &calendar_origin {
        origin.validate()?;
    }
    start(&state);
    blocking(move || {
        let elapsed = || begin.elapsed().as_micros();
        let dispatch = elapsed();
        let document = state.network(&network_id)?;
        if expected_network_sha256
            .is_some_and(|expected| expected != document.network_sha256)
        {
            return Err(Problem::new(
                StatusCode::CONFLICT,
                "expected_network_sha256",
                "la révision du réseau a changé avant la mise en file",
            )
            .with_object(network_id));
        }
        let network = elapsed();
        let binary_sha256 = binary()?.to_owned();
        let identity = elapsed();
        let frozen = Frozen {
            binary_sha256,
            network_id: network_id.clone(),
            network: Arc::clone(&document.network),
            study,
            calendar_origin,
        };
        let input = serde_json::to_string(&frozen).map_err(Problem::internal)?;
        let digest = Fingerprint::from_bytes(input.as_bytes());
        let freeze = elapsed();
        // Validate the effective model and boundary schedule before queueing.
        Job::for_network(&state, document, frozen.study)?;
        let validation = elapsed();
        if !state
            .repository
            .submit(&id, &network_id, digest.as_str(), &input)
            .map_err(Problem::internal)?
        {
            return Err(Problem::new(
                StatusCode::CONFLICT,
                "id",
                "identifiant déjà attribué à une autre étude, révision ou version du moteur",
            ));
        }
        let queued = elapsed();
        let ticket = known(&id, state.repository.job(&id))?;
        // Cumulative microseconds only. Never log the body, actor, token or job identifier.
        tracing::debug!(target: "gazflow_admission",
            "admission-us {dispatch} {network} {identity} {freeze} {validation} {queued} {}",
            elapsed());
        Ok((StatusCode::ACCEPTED, ticket))
    })
    .await
}

pub(in crate::api::v2) async fn status(
    RouteState(state): RouteState<State>,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    start(&state);
    blocking(move || known(&id, state.repository.job(&id))).await
}
pub(in crate::api::v2) async fn cancel(
    RouteState(state): RouteState<State>,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    blocking(move || known(&id, state.repository.cancel(&id))).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api::v2) struct Page {
    after: Option<i64>,
    limit: Option<usize>,
}

pub(in crate::api::v2) async fn blocks(
    RouteState(state): RouteState<State>,
    Path(id): Path<String>,
    page: std::result::Result<Query<Page>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Value>> {
    let Query(page) = page.map_err(|_| Problem::input("page", "paramètres de page invalides"))?;
    let after = page.after.unwrap_or(0);
    let limit = page.limit.unwrap_or(4);
    if after < 0 || !(1..=16).contains(&limit) {
        return Err(Problem::input(
            "page",
            "after positif ou nul et limit entre 1 et 16",
        ));
    }
    blocking(move || known(&id, state.repository.blocks(&id, after, limit))).await
}

/// One consumer per server. Separate servers may share SQLite. A fresh random
/// owner on each claim prevents writes by stale workers after a lease expires.
pub(in crate::api::v2) fn start(state: &State) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        return;
    };
    state.queue_started.get_or_init(|| {
        handle.spawn(consume(Arc::downgrade(state)));
    });
}

async fn consume(weak: std::sync::Weak<super::super::Runtime>) {
    while let Some(state) = weak.upgrade() {
        let Ok(permit) = Arc::clone(&state.simulation_slots).acquire_owned().await else {
            return;
        };
        let db = state.repository.clone();
        let owner = state.run_id("worker");
        match tokio::task::spawn_blocking(move || db.claim(&owner)).await {
            Ok(Ok(Some(claim))) => {
                supervise(state, claim, permit).await;
                continue;
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => tracing::error!(?error, "lecture impossible de la file"),
            Err(error) => tracing::error!(?error, "interruption de la lecture de la file"),
        }
        drop(permit);
        drop(state);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn supervise(state: State, claim: Claim, permit: tokio::sync::OwnedSemaphorePermit) {
    let claim = Arc::new(claim);
    let worker = Arc::clone(&claim);
    let repo = state.repository.clone();
    let mut task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        run(&state, &worker)
    });
    let outcome = loop {
        tokio::select! {
            result = &mut task => break result.map_err(anyhow::Error::from).and_then(|r| r),
            _ = tokio::time::sleep(Duration::from_secs(15)) => {
                let db = repo.clone();
                let lease = Arc::clone(&claim);
                match tokio::task::spawn_blocking(move || db.heartbeat(&lease.id, &lease.owner)).await {
                    Ok(Ok(true)) => {}
                    Ok(Ok(false)) => return,
                    // Until a different worker claims the job, the current calculation
                    // can still commit. Ownership is checked inside every transaction.
                    _ => tracing::warn!(job = claim.id, "renouvellement du bail impossible"),
                }
            }
        }
    };
    if let Err(error) = outcome {
        tracing::error!(job = claim.id, ?error, "échec de la campagne");
        let reason = if error.to_string().starts_with("reprise refusée") {
            error.to_string()
        } else {
            "échec du calcul ou de son enregistrement".to_owned()
        };
        if !matches!(
            tokio::task::spawn_blocking(move || repo.fail_job(&claim, &reason)).await,
            Ok(Ok(()))
        ) {
            tracing::error!("échec de clôture");
        }
    }
}

#[derive(Default)]
struct Buffer {
    number: i64,
    hash: Sha256,
    times: Vec<f64>,
    outputs: Vec<Value>,
    output_prefix_sha256: Vec<String>,
}
impl Buffer {
    fn publish(&mut self, output: Value) {
        // The current accepted step is already in the digest, including off-grid history.
        self.output_prefix_sha256
            .push(format!("{:x}", self.hash.clone().finalize()));
        self.outputs.push(output);
    }

    fn flush(&mut self, db: &ScenarioRepo, claim: &Claim) -> anyhow::Result<bool> {
        if self.times.is_empty() {
            return Ok(true);
        }
        self.number += 1;
        let block = json!({
            "times_s": std::mem::take(&mut self.times),
            "outputs": std::mem::take(&mut self.outputs),
            "output_prefix_sha256": std::mem::take(&mut self.output_prefix_sha256),
            "checkpoint_sha256": format!("{:x}", self.hash.finalize_reset()),
        });
        db.check_block(claim, self.number, &block)
    }
}

fn run(state: &State, claim: &Claim) -> anyhow::Result<()> {
    anyhow::ensure!(
        Fingerprint::from_bytes(claim.input.as_bytes()).as_str() == claim.digest,
        "reprise refusée, entrées altérées"
    );
    let frozen: Frozen = serde_json::from_str(&claim.input)?;
    anyhow::ensure!(
        Some(frozen.binary_sha256.as_str()) == super::super::study_archive::binary_digest(),
        "reprise refusée, version du moteur différente"
    );
    let document = NetworkDocument::new(frozen.network_id, Arc::unwrap_or_clone(frozen.network))
        .map_err(|p| anyhow::anyhow!(p.body.reason))?;
    let mut job = Job::for_network(state, Arc::new(document), frozen.study)
        .map_err(|p| anyhow::anyhow!(p.body.reason))?;
    job.run_id = claim.id.clone();
    job.calendar_origin = frozen.calendar_origin;
    let study = job.prepared.study();
    let db = &state.repository;
    let mut buffer = Buffer::default();
    let mut failure = None;
    let outcome = job
        .prepared
        .run_while(|sample, eos, publish, diagnostics, summary| {
            let attempt = (|| -> anyhow::Result<bool> {
                if !db.owns(claim)? {
                    return Ok(false);
                }
                // Check every accepted physical state, including on reduced grids.
                // A block also binds the accumulated indicators and delayed events.
                serde_json::to_writer(&mut buffer.hash, &(sample, diagnostics, summary))?;
                buffer.times.push(sample.time_s);
                if publish {
                    buffer.publish(
                        step_frame(
                            sample,
                            job.prepared.normal_density_kg_m3(),
                            &job.document.network,
                            eos,
                            study.model.reference_conditions,
                            study.quality.as_ref(),
                        )
                        .map_err(anyhow::Error::msg)?,
                    );
                }
                if buffer.times.len() == BLOCK {
                    return buffer.flush(db, claim);
                }
                Ok(true)
            })();
            match attempt {
                Ok(proceed) => proceed,
                Err(error) => {
                    failure = Some(error);
                    false
                }
            }
        })?;
    if let Some(e) = failure {
        return Err(e);
    }
    let Some(execution) = outcome else {
        return Ok(());
    };
    if !buffer.flush(db, claim)? {
        return Ok(());
    }
    anyhow::ensure!(
        buffer.number >= claim.blocks,
        "reprise refusée, préfixe incomplet"
    );
    let mut result = job.terminal(&execution, None);
    if let Some(origin) = &job.calendar_origin {
        result["calendar_origin"] = json!(origin);
    }
    db.finish(claim, buffer.number, &result)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_prefixes_include_hidden_steps_and_reset_per_block() -> anyhow::Result<()> {
        let db = ScenarioRepo::open(None)?;
        assert!(db.submit("test", "network", "digest", "input")?);
        let claim = db.claim("worker")?.unwrap();
        let mut buffer = Buffer::default();
        for (i, byte) in b"abcdef".iter().enumerate() {
            buffer.hash.update([*byte]);
            buffer.times.push((i + 1) as f64);
            if matches!(byte, b'b' | b'c' | b'f') {
                buffer.publish(json!({"time_s": i + 1}));
            }
            if matches!(byte, b'd' | b'e' | b'f') {
                assert!(buffer.flush(&db, &claim)?);
            }
        }
        let page = db.blocks("test", 0, 4)?.unwrap();
        let digest = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
        let first = &page["blocks"][0]["block"];
        assert_eq!(
            first["output_prefix_sha256"],
            json!([digest(b"ab"), digest(b"abc")])
        );
        assert_eq!(first["checkpoint_sha256"], digest(b"abcd"));
        let empty = &page["blocks"][1]["block"];
        assert_eq!(empty["output_prefix_sha256"], json!([]));
        assert_eq!(empty["checkpoint_sha256"], digest(b"e"));
        let last = &page["blocks"][2]["block"];
        assert_eq!(last["output_prefix_sha256"], json!([digest(b"f")]));
        assert_eq!(last["checkpoint_sha256"], digest(b"f"));
        Ok(())
    }
}
