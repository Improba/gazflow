//! Valide un dossier de tables CSV et imprime son compte rendu d'import (JSON).
use anyhow::{Result, bail};
use gazflow_io::v2::tables::import_dir;
use std::{env, io, path::PathBuf};

fn main() -> Result<()> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [dir] = args.as_slice() else {
        bail!("usage: tables-import DOSSIER");
    };
    let imported = import_dir(dir)?;
    serde_json::to_writer_pretty(io::stdout().lock(), &imported.report)?;
    println!();
    Ok(())
}
