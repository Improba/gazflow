//! CLI for the neutral validation harness, without filesystem effects in gazflow-core itself.

#[path = "../tests/validation/mod.rs"]
mod validation;

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<bool, String> {
    let mut args = std::env::args_os().skip(1);
    let cases = PathBuf::from(args.next().ok_or("usage: validation_cases CASES [--observations PATH] [--check-matrix PATH | --write-matrix PATH] [--allow-missing-core]")?);
    let mut observations = None;
    let mut matrix = None;
    let mut allow_missing_core = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--observations") => {
                observations = Some(PathBuf::from(
                    args.next().ok_or("chemin d’observations manquant")?,
                ))
            }
            Some("--check-matrix" | "--write-matrix") => {
                if matrix.is_some() {
                    return Err("une seule option de matrice est permise".into());
                }
                matrix = Some((
                    PathBuf::from(args.next().ok_or("chemin de matrice manquant")?),
                    arg == "--write-matrix",
                ));
            }
            Some("--allow-missing-core") => allow_missing_core = true,
            _ => return Err(format!("option inconnue {arg:?}")),
        }
    }
    if observations.as_ref().is_some_and(|path| !path.is_dir()) {
        return Err("répertoire d’observations introuvable".into());
    }
    let rows = validation::run_all(&cases, observations.as_deref())?;
    println!(
        "{}",
        serde_json::to_string_pretty(&rows).map_err(|err| err.to_string())?
    );
    if let Some((path, write)) = matrix {
        validation::update_matrix(&path, &rows, write)?;
    }
    Ok(!rows.iter().any(|row| row.fails_gate(allow_missing_core)))
}
