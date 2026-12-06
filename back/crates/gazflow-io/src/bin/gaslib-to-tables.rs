//! Exporte une instance GasLib (`.net`, `.cs`, option `.scn`) vers le format de tables CSV.
//!
//! Les débits en volume sont convertis avec la masse volumique normale `--density` (kg/m3),
//! hypothèse à reprendre dans l'étude. Avec `--scn`, les nominations fixes deviennent des
//! conditions de cas ; les pressions imposées se donnent par `--pressure NŒUD=bar_absolu`.
use anyhow::{Context, Result, bail};
use gazflow_core::units::Pressure;
use gazflow_io::v2::{gaslib, tables};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let mut files: Vec<PathBuf> = Vec::new();
    let (mut density, mut scn, mut pressures) = (None, None, BTreeMap::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--density" => density = Some(args.next().context("--density VALEUR")?.parse::<f64>()?),
            "--scn" => scn = Some(PathBuf::from(args.next().context("--scn FICHIER")?)),
            "--pressure" => {
                let pair = args.next().context("--pressure NOEUD=BAR")?;
                let (node, bar) = pair.split_once('=').context("--pressure NOEUD=BAR")?;
                pressures.insert(node.to_string(), Pressure::from_bar_abs(bar.parse()?)?);
            }
            _ => files.push(PathBuf::from(arg)),
        }
    }
    let (net, cs, out) = match files.as_slice() {
        [net, cs, out] => (net, Some(cs.as_path()), out),
        [net, out] => (net, None, out),
        _ => bail!("usage: gaslib-to-tables NET [CS] DOSSIER --density KG_M3 [--scn SCN] [--pressure NOEUD=BAR]..."),
    };
    let density = density.context("--density est obligatoire (masse volumique normale en kg/m3)")?;
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(density),
        ..Default::default()
    };
    let source = gaslib::load_network(net, cs)?;
    let network = source.to_mass_flow_network(&densities)?;
    let conditions = match &scn {
        Some(scn) => {
            let nomination = gaslib::load_nomination(scn, &network)?;
            Some(nomination.to_simulation_conditions(&network, &densities, pressures)?)
        }
        None => None,
    };
    fs::create_dir_all(out)?;
    tables::export_dir(&network, conditions.as_ref(), out)?;
    Ok(())
}
