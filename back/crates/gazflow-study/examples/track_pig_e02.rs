//! Two hypothetical runs on GasLib-11, without and with a synthetic branch observation.
//! Optionally replay a supplied TrackingPlan JSON file on this same network.

use gazflow_core::result::Fingerprint;
use gazflow_io::{v2::gaslib::load_network, workspace};
use gazflow_study::pig_tracking::{BranchObservation, Outcome, SpeedInterval, TrackingPlan, track};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = workspace::data_dir();
    let net = dir.join("GasLib-11.net");
    let cs = dir.join("GasLib-11.cs");
    let network = load_network(&net, Some(&cs))?.network;
    let mut args = std::env::args_os().skip(1);
    let path = args.next();
    if args.next().is_some() {
        return Err("usage: track_pig_e02 [plan.json]".into());
    }
    let runs = if let Some(path) = path {
        let plan: TrackingPlan = serde_json::from_slice(&std::fs::read(path)?)?;
        vec![json!({"input": plan, "track": track(&network,&plan)?})]
    } else {
        let mut plan = TrackingPlan {
            launch_node: "N01".into(),
            first_pipe: "pipe02_N01_N02".into(),
            receiver_node: "exit01".into(),
            speeds: vec![SpeedInterval {
                until_s: 60000.0,
                speed_m_s: 2.0,
            }],
            observations: vec![],
        };
        let ambiguous = track(&network, &plan)?;
        assert_eq!(
            ambiguous.outcome,
            Outcome::Ambiguous {
                candidates: vec!["pipe04_N02_exit01".into(), "pipe05_N02_N04".into()]
            }
        );
        assert_eq!(ambiguous.positions.last().unwrap().time_s, 27500.0);
        let first = json!({"input":plan, "track": ambiguous});
        plan.observations.push(BranchObservation {
            time_s: 27500.0,
            node: "N02".into(),
            incoming_pipe: plan.first_pipe.clone(),
            outgoing_pipe: "pipe04_N02_exit01".into(),
        });
        let received = track(&network, &plan)?;
        assert_eq!(received.outcome, Outcome::Received);
        let end = received.positions.last().unwrap();
        assert_eq!((end.time_s, end.distance_m), (55000.0, 110000.0));
        vec![first, json!({"input":plan, "track":received})]
    };
    let report = json!({
        "model":"prescribed_speed_only",
        "network":"GasLib-11",
        "net_sha256":Fingerprint::from_bytes(&std::fs::read(net)?),
        "cs_sha256":Fingerprint::from_bytes(&std::fs::read(cs)?),
        "runs":runs
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
