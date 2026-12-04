//! Convert a cartographic layer pair to a validated v2 network and an import report.
use anyhow::{Context, Result, bail};
use gazflow_io::v2::cartography::{Mapping, import};
use std::{env, fs, io, path::PathBuf};

fn main() -> Result<()> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [mapping, nodes, edges] = args.as_slice() else {
        bail!("usage: cartography-import MAPPING.yaml NODES EDGES");
    };
    let config: Mapping = serde_yaml::from_slice(
        &fs::read(mapping).with_context(|| format!("read {}", mapping.display()))?,
    )
    .with_context(|| format!("parse {}", mapping.display()))?;
    let result = import(nodes, edges, &config)?;
    serde_json::to_writer_pretty(io::stdout().lock(), &result)?;
    Ok(())
}
