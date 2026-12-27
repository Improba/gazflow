//! Read a single pressure campaign from stdin. Exit 0 for pending or verified,
//! 1 for a veto and 2 for invalid evidence or an I/O failure.

use std::{error::Error, io, process::ExitCode};

use gazflow_study::planning::pilotage::external::Campaign;

fn execute() -> Result<ExitCode, Box<dyn Error>> {
    let campaign: Campaign = serde_json::from_reader(io::stdin().lock())?;
    let decision = campaign.advance()?;
    serde_json::to_writer_pretty(io::stdout().lock(), &decision)?;
    Ok(if decision.reason.is_some() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn main() -> ExitCode {
    execute().unwrap_or_else(|error| {
        eprintln!("{error}");
        ExitCode::from(2)
    })
}
