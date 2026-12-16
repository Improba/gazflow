//! Reproducible C07 service comparison; an optional, operator-selected Python adapter ranks choices.
#[path = "../tests/support/ranked_case.rs"]
mod ranked_case;

use gazflow_study::nova::ranked::{RankedCandidate, Ranker, RankingRequest, search_fixed_choices};
use serde_json::json;
use std::{
    error::Error,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

struct PythonRanker(PathBuf);

impl Ranker for PythonRanker {
    fn propose(&mut self, request: &RankingRequest<'_>) -> Result<Option<RankedCandidate>, String> {
        invoke(&self.0, request).map_err(|why| why.to_string())
    }
}

fn invoke(path: &Path, request: &RankingRequest<'_>) -> Result<Option<RankedCandidate>, Box<dyn Error>> {
    // The operator supplies this local example adapter. No study data become a command or argument.
    let mut child = Command::new("timeout")
        .args(["--kill-after=1s", "3s", "python3"])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let encoded = serde_json::to_vec(request)?;
    let sent = child.stdin.take().ok_or("adapter has no input pipe")?.write_all(&encoded);
    let response = child.wait_with_output()?;
    sent?;
    if !response.status.success() {
        return Err(format!("optional ranker {status}", status = response.status).into());
    }
    if response.stdout.len() > 1024 * 1024 {
        return Err("optional ranker reply exceeds 1 MiB".into());
    }
    Ok(serde_json::from_slice(&response.stdout)?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let adapter = std::env::args_os().nth(1).map(|path| PythonRanker(path.into()));
    let mut rows = Vec::new();
    for case in ranked_case::CASES.into_iter().chain(["nominal-valve"]) {
        let with_valve = case == "nominal-valve";
        let (study, nominated, plan) = ranked_case::load(
            if with_valve { "nominal" } else { case },
            with_valve,
        );
        let exhaustive = search_fixed_choices(&nominated, &study, &plan, None)?;
        let mut ranker = adapter.as_ref().map(|ranker| PythonRanker(ranker.0.clone()));
        let mut bounded_plan = plan;
        if case == "nominal" {
            bounded_plan.max_replays = 1;
        }
        let bounded_reference = search_fixed_choices(&nominated, &study, &bounded_plan, None)?;
        let ranked = search_fixed_choices(
            &nominated,
            &study,
            &bounded_plan,
            ranker.as_mut().map(|value| value as &mut dyn Ranker),
        )?;
        let verified_cost = |report: &gazflow_study::nova::ranked::ChoiceReport| {
            report.best.as_ref().map(|best| best.objective_value)
        };
        rows.push(json!({
            "case": case,
            "exhaustive_cost": verified_cost(&exhaustive),
            "exhaustive_replays": exhaustive.attempts.len(),
            "equal_budget_reference_cost": verified_cost(&bounded_reference),
            "ranked_cost": verified_cost(&ranked),
            "ranked_replays": ranked.attempts.len(),
            "domain_empty": ranked.domain_empty,
            "untested_remain": ranked.configurations_remaining,
            "optional_solver_configured": adapter.is_some(),
            "proposals": ranked.proposals,
            "diagnostic": ranked.ranking_diagnostic,
            "ranked_attempts": ranked.attempts,
            "winner": ranked.best.as_ref().map(|best| &best.choices),
        }));
    }
    println!("{}", serde_json::to_string_pretty(&rows)?);
    Ok(())
}
