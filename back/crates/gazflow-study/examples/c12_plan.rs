//! Replay one C12 dispatch through the existing C11 service, without a server or IPOPT.
use std::{env, io::Read, sync::Arc};

use gazflow_core::{network::Network, result::Fingerprint};
use gazflow_study::{
    TransientInput,
    planning::{Dispatch, ReplayLimits, SearchBudget, compare_plans},
};
use serde::Deserialize;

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
    let cpus = std::thread::available_parallelism()?.get();
    if !matches!(cpus, 1 | 2 | 4)
        || env::var("RAYON_NUM_THREADS")?.parse::<usize>()? != cpus
        || env::var("OMP_NUM_THREADS")? != "1"
    {
        return Err("C12 requires bounded CPU affinity and single-threaded OpenMP".into());
    }
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes)?;
    let case: Case = serde_json::from_slice(&bytes)?;
    let result = compare_plans(
        Arc::new(case.network),
        &case.template,
        &case.dispatch,
        case.budget,
        case.limits,
    )?;
    println!(
        "{}",
        serde_json::to_string(&serde_json::json!({
            "cpus": cpus,
            "input_sha256": Fingerprint::from_bytes(&bytes),
            "result": result,
        }))?
    );
    Ok(())
}
