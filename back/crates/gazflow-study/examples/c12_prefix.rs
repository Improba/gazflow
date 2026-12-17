//! Serial C12 witness. The family with the stricter threshold starts with an empty history.
use std::{env, io::Read, sync::Arc, time::Instant};

use gazflow_core::{network::Network, result::Fingerprint};
use gazflow_study::{
    TransientInput,
    planning::{Dispatch, ReplayLimits, SearchBudget, compare_plans, prefix::Family},
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    network: Network,
    template: TransientInput,
    dispatch: Dispatch,
    budget: SearchBudget,
    limits: ReplayLimits,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::thread::available_parallelism()?.get() != 1
        || env::var("RAYON_NUM_THREADS")? != "1" || env::var("OMP_NUM_THREADS")? != "1"
    {
        return Err("single CPU, single-threaded C12 process required".into());
    }
    let mode = env::args().nth(1).ok_or("expected ordinary, full or reuse")?;
    if !matches!(mode.as_str(), "ordinary" | "full" | "reuse") {
        return Err("unknown C12 mode".into());
    }
    let mut bytes = Vec::new();
    std::io::stdin().take(1_048_576).read_to_end(&mut bytes)?;
    let cases: [Case; 8] = serde_json::from_slice(&bytes)?;
    let mut results = Vec::new();
    let mut evidence = Vec::new();
    let started = Instant::now();
    for group in [&cases[..7], &cases[7..]] {
        let first = &group[0];
        let family = Family::new(
            mode == "reuse", &first.network, &first.template, &first.dispatch,
            first.budget, first.limits,
        )?;
        for case in group {
            let network = Arc::new(case.network.clone());
            let result = if mode == "ordinary" {
                compare_plans(network, &case.template, &case.dispatch, case.budget, case.limits)?
            } else {
                family.compare(network, &case.template, &case.dispatch, case.budget, case.limits)?
            };
            results.push(result);
        }
        evidence.push(family.evidence()?);
    }
    let elapsed_ns = started.elapsed().as_nanos() as u64;
    println!("{}", json!({
        "mode":mode, "input_sha256":Fingerprint::from_bytes(&bytes), "elapsed_ns":elapsed_ns,
        "results":results, "evidence":evidence,
    }));
    Ok(())
}
