//! Reading of an uploaded network: GasLib, tables or cartographic layers.

use super::*;

pub(super) type Parts = HashMap<String, Vec<u8>>;

pub(super) fn required<'a>(parts: &'a Parts, field: &str) -> Result<&'a [u8]> {
    parts
        .get(field)
        .map(Vec::as_slice)
        .ok_or_else(|| Problem::input(field, "partie multipart requise"))
}

pub(super) fn text<'a>(bytes: &'a [u8], field: &str) -> Result<&'a str> {
    let text =
        std::str::from_utf8(bytes).map_err(|error| Problem::input(field, error.to_string()))?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn fields(parts: &Parts, allowed: &[&str]) -> Result<()> {
    if let Some(name) = parts.keys().find(|name| !allowed.contains(&name.as_str())) {
        Err(Problem::input(
            name,
            "partie multipart inconnue pour ce format",
        ))
    } else {
        Ok(())
    }
}

pub(super) struct ParsedUpload {
    pub(super) network: Network,
    pub(super) applied: Vec<AppliedValue>,
    pub(super) nomination: Option<StoredNomination>,
    pub(super) conditions: Option<SimulationConditions>,
    pub(super) table_report: Option<tables::ImportReport>,
}

pub(super) fn parse_upload(parts: Parts) -> Result<ParsedUpload> {
    match text(required(&parts, "format")?, "format")? {
        "gaslib" => {
            fields(
                &parts,
                &[
                    "format",
                    "net",
                    "cs",
                    "scn",
                    "atmosphere_pa_abs",
                    "flow_densities",
                    "inlet_pressure_review",
                ],
            )?;
            let raw = text(required(&parts, "atmosphere_pa_abs")?, "atmosphere_pa_abs")?;
            let value = raw
                .parse::<f64>()
                .map_err(|error| Problem::input("atmosphere_pa_abs", error.to_string()))?;
            let pressure = Pressure::from_pascals(value)
                .map_err(|error| Problem::input("atmosphere_pa_abs", error.to_string()))?;
            let options = ReadOptions {
                gauge_atmosphere: pressure,
            };
            let net = text(required(&parts, "net")?, "net")?;
            let cs = parts.get("cs").map(|bytes| text(bytes, "cs")).transpose()?;
            let mut applied = vec![AppliedValue {
                object: "network".to_owned(),
                field: "atmosphere_pa_abs".to_owned(),
                source: "request",
                value: json!(value),
            }];
            let typed = if let Some(review) = parts.get("inlet_pressure_review") {
                let review: gaslib::InletPressureReview = serde_json::from_slice(review)
                    .map_err(|error| Problem::input("inlet_pressure_review", error.to_string()))?;
                let original = std::str::from_utf8(required(&parts, "net")?)
                    .map_err(|error| Problem::input("net", error.to_string()))?;
                let (network, reviewed) =
                    gaslib::parse_network_with_pressure_review(original, cs, options, &review)?;
                applied.push(AppliedValue {
                    object: "network".into(),
                    field: "inlet_pressure_review".into(),
                    source: "review",
                    value: serde_json::to_value(&review).map_err(Problem::internal)?,
                });
                for row in reviewed {
                    applied.push(AppliedValue {
                        object: row.object.clone(),
                        field: "pressureInMin".into(),
                        source: "review",
                        value: serde_json::to_value(row).map_err(Problem::internal)?,
                    });
                }
                network
            } else {
                gaslib::parse_network_with_options(net, cs, options)?
            };
            let nomination = if let Some(scn) = parts.get("scn") {
                let nomination = gaslib::parse_nomination_with_options(text(scn, "scn")?, options)?;
                nomination.validate_network(&typed.network)?;
                Some(nomination)
            } else {
                None
            };
            let densities = match parts.get("flow_densities") {
                Some(bytes) => {
                    let densities: FlowDensities = serde_json::from_slice(bytes)
                        .map_err(|error| Problem::input("flow_densities", error.to_string()))?;
                    if densities
                        .common_kg_m3
                        .iter()
                        .chain(densities.by_id_kg_m3.values())
                        .any(|value| !value.is_finite() || *value <= 0.0)
                    {
                        return Err(Problem::input(
                            "flow_densities",
                            "les densités requises sont finies et positives",
                        ));
                    }
                    if let Some(id) = densities
                        .by_id_kg_m3
                        .keys()
                        .find(|id| !typed.declared_flow_bounds.contains_key(*id))
                    {
                        return Err(Problem::input(
                            "flow_densities.by_id_kg_m3",
                            "aucune borne de débit à convertir",
                        )
                        .with_object(id.clone()));
                    }
                    applied.push(AppliedValue {
                        object: "network".to_owned(),
                        field: "flow_densities".to_owned(),
                        source: "request",
                        value: serde_json::to_value(&densities).map_err(Problem::internal)?,
                    });
                    densities
                }
                None => FlowDensities::default(),
            };
            Ok(ParsedUpload {
                network: typed.to_mass_flow_network(&densities)?,
                applied,
                nomination: nomination.map(|nomination| StoredNomination {
                    nomination,
                    densities,
                }),
                conditions: None,
                table_report: None,
            })
        }
        "tables" => {
            let directory = tempfile::tempdir().map_err(Problem::internal)?;
            for (name, data) in &parts {
                if name == "format" || name == pressure_provenance::FILE {
                    continue;
                }
                // Never use client filenames. Accept only exact field names from the importer.
                if !tables::is_table_file(name) {
                    return Err(Problem::input(name, "table inconnue"));
                }
                fs::write(directory.path().join(name), data).map_err(Problem::internal)?;
            }
            let imported = tables::import_dir(directory.path()).map_err(|error| {
                Problem::input(format!("{}:{}", error.file, error.line), error.to_string())
            })?;
            let applied = pressure_provenance::read(&parts, &imported.network)?;
            Ok(ParsedUpload {
                network: imported.network,
                applied,
                nomination: None,
                conditions: imported.has_case.then_some(imported.conditions),
                table_report: Some(imported.report),
            })
        }
        "cartography" => {
            fields(&parts, &["format", "mapping", "nodes", "edges"])?;
            let mapping: Mapping = serde_json::from_slice(required(&parts, "mapping")?)
                .map_err(|error| Problem::input("mapping", error.to_string()))?;
            let temp = tempfile::tempdir().map_err(Problem::internal)?;
            let nodes = write_layer(
                temp.path(),
                "nodes",
                required(&parts, "nodes")?,
                &mapping.format,
            )?;
            let edges = write_layer(
                temp.path(),
                "edges",
                required(&parts, "edges")?,
                &mapping.format,
            )?;
            let imported = cartography::import(&nodes, &edges, &mapping)
                .map_err(|error| reader_error(error, temp.path()))?;
            Ok(ParsedUpload {
                network: imported.network,
                applied: imported.applied,
                nomination: None,
                conditions: Some(imported.conditions),
                table_report: None,
            })
        }
        _ => Err(Problem::input(
            "format",
            "format gaslib, tables ou cartography requis",
        )),
    }
}

fn write_layer(dir: &Path, role: &str, bytes: &[u8], format: &Format) -> Result<PathBuf> {
    let extension = match format {
        Format::Csv => "csv",
        Format::Geojson => "geojson",
        Format::Shapefile => return unzip_layer(dir, role, bytes),
    };
    let path = dir.join(format!("{role}.{extension}"));
    fs::write(&path, bytes).map_err(Problem::internal)?;
    Ok(path)
}

fn unzip_layer(dir: &Path, role: &str, data: &[u8]) -> Result<PathBuf> {
    const MAX_UNCOMPRESSED: u64 = 64 * 1024 * 1024;
    let mut zip = zip::ZipArchive::new(Cursor::new(data))
        .map_err(|error| Problem::input(role, error.to_string()))?;
    let destination = dir.join(role);
    fs::create_dir(&destination).map_err(Problem::internal)?;
    let mut shape = None;
    let mut remaining = MAX_UNCOMPRESSED;
    for i in 0..zip.len() {
        let file = zip
            .by_index(i)
            .map_err(|error| Problem::input(role, error.to_string()))?;
        if file.is_dir() {
            continue;
        }
        let name = file
            .enclosed_name()
            .and_then(|path| path.file_name().map(|name| name.to_owned()))
            .ok_or_else(|| Problem::input(role, "chemin ZIP non valide"))?;
        let path = destination.join(name);
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        if !["shp", "shx", "dbf", "prj", "cpg"]
            .iter()
            .any(|e| extension.eq_ignore_ascii_case(e))
        {
            continue;
        }
        if file.size() > remaining {
            return Err(Problem::input(
                role,
                "couche ZIP décompressée trop volumineuse",
            ));
        }
        let mut output =
            File::create_new(&path).map_err(|error| Problem::input(role, error.to_string()))?;
        let written = std::io::copy(&mut file.take(remaining + 1), &mut output)
            .map_err(|error| Problem::input(role, error.to_string()))?;
        remaining = remaining
            .checked_sub(written)
            .ok_or_else(|| Problem::input(role, "couche ZIP décompressée trop volumineuse"))?;
        if extension.eq_ignore_ascii_case("shp") && shape.replace(path).is_some() {
            return Err(Problem::input(role, "plusieurs shapefiles pour une couche"));
        }
    }
    shape.ok_or_else(|| Problem::input(role, "shapefile .shp absent de la couche ZIP"))
}

/// Keeps a short reason for the user. A Python traceback or a server path
/// stays in the server log.
fn reader_error(
    mut error: gazflow_io::v2::ImportError,
    temp: &Path,
) -> gazflow_io::v2::ImportError {
    if error.object != "cartography" || error.field != "reader" {
        return error;
    }
    let full = std::mem::take(&mut error.message);
    let last = full.lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let temp = temp.to_string_lossy();
    let mut reason: String = last
        .replace(&format!("{temp}{}", std::path::MAIN_SEPARATOR), "")
        .replace(temp.as_ref(), "")
        .chars()
        .take(300)
        .collect();
    if full.trim() != last || reason != last {
        tracing::warn!(detail = %full, "lecteur cartographique en échec");
    }
    if full.contains("Traceback") {
        reason = format!("lecture cartographique impossible ({reason}), détail dans le journal du serveur");
    }
    error.message = reason;
    error
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(message: &str) -> gazflow_io::v2::ImportError {
        gazflow_io::v2::ImportError {
            object: "cartography".to_owned(),
            field: "reader".to_owned(),
            message: message.to_owned(),
        }
    }

    #[test]
    fn the_reader_error_keeps_a_short_reason_without_server_paths() {
        let temp = Path::new("/tmp/.tmpAbC123");
        let traceback = "Traceback (most recent call last):\n  File \"<string>\", line 3, in <module>\n  \
            File \"/usr/lib/python3/dist-packages/pyproj/__init__.py\", line 49\n\
            ImportError: libproj.so.25: cannot open shared object file\n";
        assert_eq!(
            reader_error(reader(traceback), temp).message,
            "lecture cartographique impossible (ImportError: libproj.so.25: cannot open shared object file), détail dans le journal du serveur"
        );
        let local = "missing local file /tmp/.tmpAbC123/nodes.shp";
        assert_eq!(
            reader_error(reader(local), temp).message,
            "missing local file nodes.shp"
        );
        let short = "nodes.shp, record 3: position outside WGS84 bounds: 1, 2";
        assert_eq!(reader_error(reader(short), temp).message, short);
        let mut other = reader(traceback);
        other.field = "mapping".to_owned();
        assert_eq!(reader_error(other, temp).message, traceback);
        let long = "x".repeat(1000);
        assert_eq!(reader_error(reader(&long), temp).message.len(), 300);
    }
}
