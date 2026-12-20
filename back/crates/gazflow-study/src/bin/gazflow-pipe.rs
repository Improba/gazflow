//! Read one isolated pipe study on stdin, write the complete JSON series to stdout.
use gazflow_study::characteristic_pipe::simulate;
use std::io::{self, Read};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut raw = Vec::new();
    const LIMIT: u64 = 4 * 1024 * 1024;
    io::stdin().lock().take(LIMIT + 1).read_to_end(&mut raw)?;
    if raw.len() as u64 > LIMIT {
        return Err("input exceeds 4 MiB".into());
    }
    let result = simulate(serde_json::from_slice(&raw)?)?;
    serde_json::to_writer(io::stdout().lock(), &result)?;
    Ok(())
}
