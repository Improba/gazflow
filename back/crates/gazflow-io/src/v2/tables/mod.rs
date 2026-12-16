//! Format d'import neutre : un dossier de tables CSV décrit un réseau et, en option, un cas.
//!
//! Le format est décrit dans `docs/architecture/import-tables.md`. L'importeur produit le
//! `Network` et les `SimulationConditions` du noyau, comme le chemin GasLib, et refuse toute
//! donnée ambiguë avec une erreur localisée (fichier, ligne, colonne). Les valeurs absentes
//! qui ont un sens pour le modèle sont listées dans le compte rendu comme hypothèses.

mod case;
mod csv;
mod export;
mod network;
mod units;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

use gazflow_core::network::{Network, NetworkError, SimulationConditions};
use serde::Serialize;

use super::ImportError;
use csv::{Row, Table};

pub use export::{ExportError, export_dir};

/// Identifiant de version du format, déclaré dans `manifest.csv`.
pub const FORMAT: &str = "gazflow-tables/1";

/// Erreur localisée : fichier, ligne physique (l'en-tête est la ligne 1) et colonne.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableError {
    pub file: String,
    pub line: usize,
    pub column: String,
    pub message: String,
}

impl TableError {
    pub(crate) fn new(file: &str, line: usize, column: &str, message: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            line,
            column: column.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.line)?;
        if !self.column.is_empty() {
            write!(f, ": colonne {}", self.column)?;
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for TableError {}

impl From<TableError> for ImportError {
    fn from(e: TableError) -> Self {
        ImportError::new(&format!("{}:{}", e.file, e.line), &e.column, e.message)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct FileSummary {
    pub file: String,
    pub rows: usize,
}

/// Valeur absente à laquelle le modèle donne un sens : à relire par l'auteur de l'étude.
#[derive(Clone, Debug, Serialize)]
pub struct Assumption {
    pub file: String,
    pub column: String,
    pub lines: Vec<usize>,
    pub meaning: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ImportReport {
    pub format: String,
    pub separator: String,
    pub files: Vec<FileSummary>,
    pub assumptions: Vec<Assumption>,
    pub notes: Vec<String>,
}

/// Réseau et, si des tables de cas sont présentes, conditions d'étude validées.
#[derive(Debug)]
pub struct ImportedCase {
    pub network: Network,
    pub conditions: SimulationConditions,
    /// Faux si le dossier ne contient aucune table de cas : `conditions` est alors vide.
    pub has_case: bool,
    pub report: ImportReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Node,
    Element,
    Gas,
    Condition,
}

pub(super) struct Ctx<'a> {
    dir: &'a Path,
    sep: char,
    pub report: ImportReport,
    pub element_ids: BTreeMap<String, (String, usize)>,
    locations: BTreeMap<(Kind, String), (String, usize)>,
}

impl Ctx<'_> {
    fn locate(&mut self, kind: Kind, id: &str, row: &Row) {
        self.locations
            .insert((kind, id.to_string()), (row.file().to_string(), row.line()));
    }

    fn open(&mut self, name: &str) -> Result<Option<Table>, TableError> {
        let path = self.dir.join(name);
        if !path.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&path).map_err(|e| TableError::new(name, 1, "", e.to_string()))?;
        let table = Table::parse(name, &bytes, self.sep)?;
        self.report.files.push(FileSummary {
            file: name.into(),
            rows: table.records.len(),
        });
        Ok(Some(table))
    }

    fn finish(&mut self, table: &Option<Table>) -> Result<(), TableError> {
        let Some(table) = table else { return Ok(()) };
        if !table.records.is_empty() {
            table.reject_unknown_columns()?;
        }
        for (column, meaning, lines) in table.blanks() {
            self.report.assumptions.push(Assumption {
                file: table.file.clone(),
                column,
                lines,
                meaning,
            });
        }
        Ok(())
    }
}

const NETWORK_FILES: [&str; 16] = [
    "nodes.csv",
    "pipes.csv",
    "short_pipes.csv",
    "resistors.csv",
    "valves.csv",
    "check_valves.csv",
    "regulators.csv",
    "cv_valves.csv",
    "stations.csv",
    "compressors.csv",
    "drives.csv",
    "configurations.csv",
    "gas_sources.csv",
    "compressor_points.csv",
    "drive_power.csv",
    "drive_consumption.csv",
];
const OTHER_FILES: [&str; 8] = [
    "manifest.csv",
    "gas_compositions.csv",
    "boundary.csv",
    "station_commands.csv",
    "station_fixed_speeds.csv",
    "station_electric_efficiency.csv",
    "regulator_commands.csv",
    "closed_elements.csv",
];

/// Exact member names accepted on disk and in a multipart import.
pub fn is_table_file(name: &str) -> bool {
    NETWORK_FILES.contains(&name) || OTHER_FILES.contains(&name)
}

fn read_manifest(dir: &Path) -> Result<char, TableError> {
    let name = "manifest.csv";
    let bytes = fs::read(dir.join(name)).map_err(|e| {
        TableError::new(name, 1, "", format!("manifeste illisible ({e}) : {name} est obligatoire"))
    })?;
    let table = Table::parse(name, &bytes, ',')?;
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    for row in table.rows() {
        let key = row.text("key")?;
        let value = row.text("value")?;
        if !["format", "separator", "description"].contains(&key.as_str()) {
            return Err(row.err("key", format!("clé inconnue {key:?}")));
        }
        if values.insert(key.clone(), value).is_some() {
            return Err(row.err("key", format!("clé en double {key:?}")));
        }
    }
    table.reject_unknown_columns()?;
    match values.get("format") {
        Some(f) if f == FORMAT => {}
        Some(f) => {
            return Err(TableError::new(name, 1, "value", format!("format {f:?} inconnu, attendu {FORMAT:?}")));
        }
        None => return Err(TableError::new(name, 1, "key", "clé format obligatoire")),
    }
    match values.get("separator").map(String::as_str) {
        Some(",") => Ok(','),
        Some(";") => Ok(';'),
        Some("tab") => Ok('\t'),
        Some(other) => Err(TableError::new(
            name,
            1,
            "value",
            format!("séparateur {other:?} inconnu, attendu , ou ; ou tab"),
        )),
        None => Err(TableError::new(name, 1, "key", "clé separator obligatoire (, ou ; ou tab)")),
    }
}

/// Importe le dossier de tables `dir`.
pub fn import_dir(dir: &Path) -> Result<ImportedCase, TableError> {
    let sep = read_manifest(dir)?;
    let entries = fs::read_dir(dir)
        .map_err(|e| TableError::new(&dir.display().to_string(), 1, "", e.to_string()))?;
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".csv"))
        .collect();
    names.sort();
    for name in &names {
        if !is_table_file(name) {
            return Err(TableError::new(
                name,
                1,
                "",
                "fichier CSV inconnu du format (faute de frappe sur le nom ?)",
            ));
        }
    }
    let mut ctx = Ctx {
        dir,
        sep,
        report: ImportReport {
            format: FORMAT.into(),
            separator: match sep {
                '\t' => "tab".into(),
                c => c.to_string(),
            },
            ..ImportReport::default()
        },
        element_ids: BTreeMap::new(),
        locations: BTreeMap::new(),
    };
    let nodes_table = ctx
        .open("nodes.csv")?
        .ok_or_else(|| TableError::new("nodes.csv", 1, "", "fichier obligatoire absent"))?;
    let tables = network::NetworkTables {
        pipes: ctx.open("pipes.csv")?,
        short_pipes: ctx.open("short_pipes.csv")?,
        resistors: ctx.open("resistors.csv")?,
        valves: ctx.open("valves.csv")?,
        check_valves: ctx.open("check_valves.csv")?,
        regulators: ctx.open("regulators.csv")?,
        cv_valves: ctx.open("cv_valves.csv")?,
        stations: ctx.open("stations.csv")?,
        compressors: ctx.open("compressors.csv")?,
        drives: ctx.open("drives.csv")?,
        compressor_points: ctx.open("compressor_points.csv")?,
        drive_power: ctx.open("drive_power.csv")?,
        drive_consumption: ctx.open("drive_consumption.csv")?,
        configurations: ctx.open("configurations.csv")?,
        gas_sources: ctx.open("gas_sources.csv")?,
        gas_compositions: ctx.open("gas_compositions.csv")?,
    };
    let case_tables = case::CaseTables {
        boundary: ctx.open("boundary.csv")?,
        station_commands: ctx.open("station_commands.csv")?,
        station_fixed_speeds: ctx.open("station_fixed_speeds.csv")?,
        station_electric_efficiency: ctx.open("station_electric_efficiency.csv")?,
        regulator_commands: ctx.open("regulator_commands.csv")?,
        closed_elements: ctx.open("closed_elements.csv")?,
    };

    let nodes = network::read_nodes(&mut ctx, &nodes_table)?;
    let node_ids = nodes.iter().map(|n| n.id.clone()).collect();
    let elements = network::read_elements(&mut ctx, &node_ids, &tables)?;
    let gas_sources = network::read_gas(&mut ctx, &nodes, &tables)?;
    let network = Network { nodes, elements, gas_sources };
    network.validate().map_err(|e| ctx.core_error(&e, false))?;

    let has_case = case_tables.any();
    let conditions = if has_case {
        let conditions = case::read_case(&mut ctx, &network, &case_tables)?;
        network
            .validate_simulation(&conditions)
            .map_err(|e| ctx.core_error(&e, true))?;
        conditions
    } else {
        ctx.report.notes.push("aucune table de cas : réseau seul, conditions vides".into());
        SimulationConditions::default()
    };

    ctx.finish(&Some(nodes_table))?;
    for table in [
        &tables.pipes, &tables.short_pipes, &tables.resistors, &tables.valves, &tables.check_valves,
        &tables.regulators, &tables.cv_valves, &tables.stations, &tables.compressors, &tables.drives,
        &tables.compressor_points, &tables.drive_power, &tables.drive_consumption,
        &tables.configurations, &tables.gas_sources, &tables.gas_compositions,
        &case_tables.boundary, &case_tables.station_commands, &case_tables.station_fixed_speeds,
        &case_tables.station_electric_efficiency, &case_tables.regulator_commands,
        &case_tables.closed_elements,
    ] {
        ctx.finish(table)?;
    }
    ctx.report.notes.sort();
    ctx.report.notes.dedup();
    Ok(ImportedCase { network, conditions, has_case, report: ctx.report })
}

/// Colonne du format qui porte un champ du noyau, quand le nom diffère.
fn column_of(field: &str) -> &str {
    match field {
        "length_m" => "length",
        "diameter_m" | "diameter_mm" => "diameter",
        "roughness_m" => "roughness",
        "elevation_m" => "elevation",
        "pressure_bounds_pa_abs" => "pressure_min",
        "mass_flow_bounds_kg_s" => "flow_min",
        "pressure_max_pa_abs" => "pressure_max",
        "heat_transfer_w_m2_k" => "heat_transfer",
        "max_differential_pa" => "max_differential",
        "normal_density_kg_m3" => "normal_density",
        "molar_mass_kg_mol" => "molar_mass",
        "calorific_value_j_m3" => "calorific_value",
        "heat_capacity_coefficients" => "heat_capacity_coefficients",
        "mole_fractions" => "mole_fraction",
        "pressure_pa_abs" => "pressure",
        "mass_injection_kg_s" => "mass_injection",
        "normal_volume_flow" => "normal_volume_injection",
        "pressure_set_pa_abs" => "pressure_set",
        other => other,
    }
}

impl Ctx<'_> {
    /// Rattache une erreur de validation du noyau à la ligne qui a défini l'objet.
    fn core_error(&self, e: &NetworkError, simulation: bool) -> TableError {
        let gas_field = ["gas_sources", "mole_fractions", "normal_density_kg_m3", "molar_mass_kg_mol",
            "calorific_value_j_m3", "heat_capacity_coefficients"];
        let kinds: &[Kind] = if gas_field.contains(&e.field) {
            &[Kind::Gas, Kind::Node]
        } else if simulation {
            &[Kind::Condition, Kind::Element, Kind::Node]
        } else {
            &[Kind::Element, Kind::Node]
        };
        let (file, line) = kinds
            .iter()
            .find_map(|k| self.locations.get(&(*k, e.object.clone())))
            .cloned()
            .unwrap_or_else(|| ("nodes.csv".to_string(), 1));
        TableError::new(
            &file,
            line,
            column_of(e.field),
            format!("{} : {} (contrôle du noyau, objet {:?})", e.field, e.message, e.object),
        )
    }
}
