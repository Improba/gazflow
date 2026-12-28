//! Compare versioned oracle fixtures with independently supplied observations.

mod gas;
mod hydraulics;
mod transient;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    schema: String,
    id: String,
    level: Level,
    kind: Kind,
    input: Value,
    comparisons: Vec<Comparison>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
enum Level {
    V1,
    V2,
    V3,
    V4,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Steady,
    GasProperties,
    Transient,
    Feasibility,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Comparison {
    path: String,
    absolute_tolerance: f64,
    relative_tolerance: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    schema: String,
    case_id: String,
    provenance: Provenance,
    results: Value,
}

#[derive(Debug, Deserialize)]
struct Provenance {
    tool: String,
    version: String,
    generated_on: String,
    command: String,
    input_sha256: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Pass,
    Fail,
    Pending,
    CrossModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Cause {
    Compared,
    NoSolver,
    InvalidInput,
    InvalidOutput,
    ToleranceExceeded,
    IterationBudgetExceeded,
    DifferentEos,
}

#[derive(Debug, Serialize)]
struct Field {
    path: String,
    reference: f64,
    observed: f64,
    absolute_error: Option<f64>,
    relative_error: Option<f64>,
    tolerance: f64,
    passed: bool,
}

#[derive(Debug, Serialize)]
pub struct Row {
    case_id: String,
    level: Option<Level>,
    target: &'static str,
    oracle: String,
    status: Status,
    cause: Cause,
    detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    cold_newton_iterations: Option<u32>,
    fields: Vec<Field>,
}

impl Row {
    /// Whether this row must fail the validation command.
    pub fn fails_gate(&self, allow_missing_core: bool) -> bool {
        self.status == Status::Fail && !(allow_missing_core && self.cause == Cause::NoSolver)
    }
}

fn report(
    case: &Case,
    target: &'static str,
    oracle: &str,
    status: Status,
    cause: Cause,
    detail: String,
) -> Row {
    Row {
        case_id: case.id.clone(),
        level: Some(case.level),
        target,
        oracle: oracle.to_owned(),
        status,
        cause,
        detail,
        cold_newton_iterations: None,
        fields: Vec::new(),
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<(T, Vec<u8>), String> {
    let raw = fs::read(path).map_err(|e| {
        format!(
            "{}: {e}",
            path.file_name().unwrap_or_default().to_string_lossy()
        )
    })?;
    let value = serde_json::from_slice(&raw).map_err(|e| {
        format!(
            "{}: {e}",
            path.file_name().unwrap_or_default().to_string_lossy()
        )
    })?;
    Ok((value, raw))
}

fn checked_case(path: &Path, id: &str) -> Result<(Case, String), String> {
    let (case, raw): (Case, _) = read_json(path)?;
    if case.schema != "validation-case/v1" || case.id != id || !valid_id(id) {
        return Err("schéma ou identifiant de cas invalide".into());
    }
    let required = match case.kind {
        Kind::GasProperties => &["gas", "points"][..],
        Kind::Steady | Kind::Transient | Kind::Feasibility => {
            &["network", "gas", "closure", "boundary_conditions"][..]
        }
    };
    if !case.input.is_object()
        || required
            .iter()
            .any(|key| case.input.get(key).is_none_or(Value::is_null))
    {
        return Err("entrée incomplète pour ce type de cas".into());
    }
    let mut pointers = BTreeSet::new();
    if case.comparisons.is_empty()
        || case.comparisons.iter().any(|item| {
            !valid_pointer(&item.path)
                || !pointers.insert(&item.path)
                || item.absolute_tolerance < 0.0
                || item.relative_tolerance < 0.0
        })
    {
        return Err("comparaisons absentes, dupliquées ou invalides".into());
    }
    Ok((case, format!("{:x}", Sha256::digest(raw))))
}

fn valid_id(id: &str) -> bool {
    let valid_alphanum = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    id.bytes().next().is_some_and(valid_alphanum)
        && id
            .bytes()
            .all(|c| valid_alphanum(c) || [b'_', b'-'].contains(&c))
}

fn valid_pointer(pointer: &str) -> bool {
    pointer.starts_with('/')
        && pointer
            .split('~')
            .skip(1)
            .all(|part| part.starts_with(['0', '1']))
}

fn checked_output(path: &Path, case: &Case, digest: &str) -> Result<Output, String> {
    let (output, _): (Output, _) = read_json(path)?;
    let provenance = &output.provenance;
    let date = provenance.generated_on.as_bytes();
    let valid_date_shape = date.len() == 10
        && date.iter().enumerate().all(|(i, b)| {
            if [4, 7].contains(&i) {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if output.schema != "validation-output/v1"
        || output.case_id != case.id
        || !output.results.is_object()
        || provenance.input_sha256 != digest
        || !valid_date_shape
        || [&provenance.tool, &provenance.version, &provenance.command]
            .iter()
            .any(|s| s.trim().is_empty())
    {
        return Err(format!(
            "{}: schéma, empreinte ou provenance invalide",
            path.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    Ok(output)
}

fn number(values: &Value, tool: &str, pointer: &str) -> Result<f64, String> {
    values
        .pointer(pointer)
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("{tool}: grandeur numérique finie manquante à {pointer}"))
}

fn numeric_value(output: &Output, pointer: &str) -> Result<f64, String> {
    number(&output.results, &output.provenance.tool, pointer)
}

fn compare(case: &Case, target: &'static str, reference: &Output, observed: &Output) -> Row {
    compare_values(
        case,
        target,
        reference,
        &observed.provenance.tool,
        &observed.results,
    )
}

fn compare_values(
    case: &Case,
    target: &'static str,
    reference: &Output,
    observed_tool: &str,
    observed_values: &Value,
) -> Row {
    let oracle = &reference.provenance.tool;
    if oracle == observed_tool {
        return report(
            case,
            target,
            oracle,
            Status::Fail,
            Cause::InvalidOutput,
            "la référence et l’observation déclarent le même outil".into(),
        );
    }
    let mut row = report(
        case,
        target,
        oracle,
        Status::Pass,
        Cause::Compared,
        String::new(),
    );
    for spec in &case.comparisons {
        let values = numeric_value(reference, &spec.path).and_then(|expected| {
            Ok((
                expected,
                number(observed_values, observed_tool, &spec.path)?,
            ))
        });
        let (expected, actual) = match values {
            Ok(values) => values,
            Err(cause) => {
                return report(
                    case,
                    target,
                    oracle,
                    Status::Fail,
                    Cause::InvalidOutput,
                    cause,
                );
            }
        };
        let delta = (actual - expected).abs();
        let relative = delta / expected.abs();
        let tolerance = spec
            .absolute_tolerance
            .max(spec.relative_tolerance * expected.abs());
        if !tolerance.is_finite() {
            return report(
                case,
                target,
                oracle,
                Status::Fail,
                Cause::InvalidInput,
                format!("tolérance non représentable à {}", spec.path),
            );
        }
        row.fields.push(Field {
            path: spec.path.clone(),
            reference: expected,
            observed: actual,
            absolute_error: delta.is_finite().then_some(delta),
            relative_error: (expected != 0.0 && relative.is_finite()).then_some(relative),
            tolerance,
            passed: delta <= tolerance,
        });
    }
    let failed = row.fields.iter().filter(|field| !field.passed).count();
    row.detail = format!(
        "{}/{} conformes",
        row.fields.len() - failed,
        row.fields.len()
    );
    if failed > 0 {
        row.status = Status::Fail;
        row.cause = Cause::ToleranceExceeded;
    }
    row
}

const L4_COLD_V4_CASES: [&str; 4] = [
    "v4_pandapipes_gaslib11",
    "v4_pandapipes_gaslib24",
    "v4_pandapipes_gaslib40",
    "v4_pandapipes_gaslib135",
];
const MAX_COLD_ITERATIONS: u32 = 15;

fn compare_cold_hydraulics(
    case: &Case,
    reference: &Output,
    values: &Value,
    iterations: u32,
) -> Row {
    let mut row = compare_values(case, "GazFlow", reference, "gazflow-core", values);
    if case.level == Level::V4 && L4_COLD_V4_CASES.contains(&case.id.as_str()) {
        row.cold_newton_iterations = Some(iterations);
        row.detail.push_str(&format!(
            ", Newton à froid {iterations}/{MAX_COLD_ITERATIONS}"
        ));
        if iterations > MAX_COLD_ITERATIONS && row.status == Status::Pass {
            row.status = Status::Fail;
            row.cause = Cause::IterationBudgetExceeded;
        }
    }
    row
}

// Two comparisons on the same states, with a different role for each oracle.
fn gas_grid_crosscheck(mut case: Case, digest: &str, dir: &Path, heos: Output) -> Vec<Row> {
    let values = match gas::evaluate(&case) {
        Ok(values) => values,
        Err(message) => {
            return vec![report(
                &case,
                "GazFlow",
                &heos.provenance.tool,
                Status::Fail,
                Cause::InvalidOutput,
                message,
            )];
        }
    };
    let mut diagnostic = compare_values(&case, "GazFlow GERG-2008", &heos, "gazflow-core", &values);
    if matches!(diagnostic.cause, Cause::Compared | Cause::ToleranceExceeded)
        && diagnostic
            .fields
            .iter()
            .all(|field| field.absolute_error.is_some())
    {
        diagnostic.status = Status::CrossModel;
        diagnostic.cause = Cause::DifferentEos;
        diagnostic.detail.push_str(" au seuil descriptif de 0,1 %");
    }
    // The primary acceptance criterion in L2 is 1e-6 relative to NIST GERG-2008.
    for spec in &mut case.comparisons {
        spec.relative_tolerance = 1e-6;
        spec.absolute_tolerance = 0.0;
    }
    let primary = match checked_output(&dir.join("nist-gerg2008.json"), &case, digest) {
        Ok(nist) => compare_values(&case, "GazFlow GERG-2008", &nist, "gazflow-core", &values),
        Err(message) => report(
            &case,
            "GazFlow GERG-2008",
            "NIST GERG-2008",
            Status::Fail,
            Cause::InvalidOutput,
            message,
        ),
    };
    vec![primary, diagnostic]
}

fn run_case(dir: &Path, observations: Option<&Path>) -> Vec<Row> {
    let id = dir.file_name().unwrap_or_default().to_string_lossy();
    let (case, digest) = match checked_case(&dir.join("case.json"), &id) {
        Ok(result) => result,
        Err(detail) => {
            return vec![Row {
                case_id: id.into_owned(),
                level: None,
                target: "GazFlow",
                oracle: String::new(),
                status: Status::Fail,
                cause: Cause::InvalidInput,
                detail,
                cold_newton_iterations: None,
                fields: Vec::new(),
            }];
        }
    };
    let reference = match checked_output(&dir.join("oracle.json"), &case, &digest) {
        Ok(result) => result,
        Err(detail) => {
            return vec![report(
                &case,
                "GazFlow",
                "",
                Status::Fail,
                Cause::InvalidOutput,
                detail,
            )];
        }
    };
    if let Some(detail) = case
        .comparisons
        .iter()
        .find_map(|spec| numeric_value(&reference, &spec.path).err())
    {
        return vec![report(
            &case,
            "GazFlow",
            &reference.provenance.tool,
            Status::Fail,
            Cause::InvalidOutput,
            detail,
        )];
    }
    let mut rows = vec![];
    let analytical_path = dir.join("analytic.json");
    if analytical_path.exists() {
        rows.push(match checked_output(&analytical_path, &case, &digest) {
            Ok(analytic) => compare(&case, "Contrôle de l’oracle", &analytic, &reference),
            Err(detail) => report(
                &case,
                "Contrôle de l’oracle",
                &reference.provenance.tool,
                Status::Fail,
                Cause::InvalidOutput,
                detail,
            ),
        });
    }
    let observation = observations.map(|root| root.join(format!("{}.json", case.id)));
    if case.id == "v2_coolprop_heos" && observation.as_ref().is_none_or(|p| !p.exists()) {
        rows.extend(gas_grid_crosscheck(case, &digest, dir, reference));
        return rows;
    }
    rows.push(match observation.filter(|path| path.exists()) {
        Some(path) => match checked_output(&path, &case, &digest) {
            Ok(observed) => compare(&case, "GazFlow", &reference, &observed),
            Err(detail) => report(
                &case,
                "GazFlow",
                &reference.provenance.tool,
                Status::Fail,
                Cause::InvalidOutput,
                detail,
            ),
        },
        None if matches!(case.kind, Kind::GasProperties)
            && (case.input.pointer("/gas/eos").and_then(Value::as_str) == Some("gerg2008")
                || (case.input.pointer("/gas/eos").and_then(Value::as_str)
                    == Some("coolprop_heos")
                    && case.input["points"].as_array().is_some_and(|pts| {
                        !pts.is_empty()
                            && pts
                                .iter()
                                .all(|p| p.get("outlet_pressure_pa_abs").is_some())
                    }))) =>
        {
            match gas::evaluate(&case) {
                Ok(values) => compare_values(&case, "GazFlow", &reference, "gazflow-core", &values),
                Err(message) => report(
                    &case,
                    "GazFlow",
                    &reference.provenance.tool,
                    Status::Fail,
                    Cause::InvalidOutput,
                    message,
                ),
            }
        }
        None if matches!(case.kind, Kind::Steady | Kind::Feasibility)
            && case.input.pointer("/gas/eos").and_then(Value::as_str) == Some("ideal")
            && (matches!(case.kind, Kind::Steady)
                || case
                    .input
                    .pointer("/boundary_conditions/pressure_pa_abs")
                    .is_some()) =>
        {
            match hydraulics::evaluate(&case) {
                Ok((values, iterations)) => {
                    compare_cold_hydraulics(&case, &reference, &values, iterations)
                }
                Err(message) => report(
                    &case,
                    "GazFlow",
                    &reference.provenance.tool,
                    Status::Fail,
                    Cause::InvalidOutput,
                    message,
                ),
            }
        }
        None if matches!(case.kind, Kind::Transient) && case.id == "v4_morgen_cha09_period" => {
            match transient::evaluate(&case) {
                Ok(values) => compare_values(&case, "GazFlow", &reference, "gazflow-core", &values),
                Err(message) => report(
                    &case,
                    "GazFlow",
                    &reference.provenance.tool,
                    Status::Fail,
                    Cause::InvalidOutput,
                    message,
                ),
            }
        }
        None => report(
            &case,
            "GazFlow",
            &reference.provenance.tool,
            if case.level == Level::V1 {
                Status::Fail
            } else {
                Status::Pending
            },
            Cause::NoSolver,
            if case.level == Level::V1 {
                "résultat hydraulique du noyau v2 manquant (L4)"
            } else {
                "observation GazFlow attendue"
            }
            .into(),
        ),
    });
    rows
}

/// Loads all versioned case directories in lexical order.
pub fn run_all(root: &Path, observations: Option<&Path>) -> Result<Vec<Row>, String> {
    let mut dirs = Vec::<PathBuf>::new();
    for entry in fs::read_dir(root).map_err(|err| format!("{}: {err}", root.display()))? {
        let entry = entry.map_err(|err| err.to_string())?;
        if entry.file_type().map_err(|err| err.to_string())?.is_dir() {
            dirs.push(entry.path());
        }
    }
    dirs.sort();
    if dirs.is_empty() {
        return Err("aucun cas de validation".into());
    }
    Ok(dirs
        .iter()
        .flat_map(|dir| run_case(dir, observations))
        .collect())
}

fn escaped(cell: &str) -> String {
    cell.replace('|', "\\|").replace(['\n', '\r'], " ")
}

fn markdown_detail(row: &Row) -> String {
    if row.fields.is_empty() {
        return match row.cause {
            Cause::NoSolver if row.level == Some(Level::V1) => {
                "Missing v2 core hydraulics result (L4)".into()
            }
            Cause::NoSolver => "Awaiting GazFlow observation".into(),
            _ => row.detail.clone(),
        };
    }
    let passed = row.fields.iter().filter(|field| field.passed).count();
    let threshold = match row.cause {
        Cause::DifferentEos => "within the 0.1% descriptive threshold",
        _ => "within tolerance",
    };
    let mut detail = format!("{passed}/{} {threshold}", row.fields.len());
    if let Some(iterations) = row.cold_newton_iterations {
        detail.push_str(&format!(
            ", cold-start Newton iterations {iterations}/{MAX_COLD_ITERATIONS}"
        ));
    }
    detail
}

/// Renders the generated region of the validation matrix.
pub fn markdown(rows: &[Row]) -> String {
    let mut text = String::from(
        "| Case | Level | Comparison | Reference | Tolerances | Max error / tolerance | Status | Detail |\n|---|---|---|---|---|---|---|---|\n",
    );
    for row in rows {
        let path = format!("[{}](cases/{}/README.md)", row.case_id, row.case_id);
        let level = row
            .level
            .map_or_else(|| "n/a".to_owned(), |level| format!("{level:?}"));
        let target = match row.target {
            "Contrôle de l’oracle" => "Oracle check",
            target => target,
        };
        let oracle = match row.oracle.as_str() {
            "Intégrale analytique p² avec entrées TRR154 FAU" => {
                "Analytical p² integral with TRR154 FAU inputs"
            }
            oracle => oracle,
        };
        let tolerance = row.level.map_or("n/a", |level| match level {
            Level::V1 => "1e−8 relative, absolute if zero",
            Level::V2 | Level::V3 | Level::V4 => "see case",
        });
        let delta = row
            .fields
            .iter()
            .map(|field| match field.absolute_error {
                Some(0.0) => 0.0,
                Some(error) if field.tolerance > 0.0 => error / field.tolerance,
                _ => f64::INFINITY,
            })
            .reduce(f64::max)
            .map_or_else(|| "n/a".into(), |v| format!("{v:.3e}"));
        let status = match row.status {
            Status::Pass => "Passed",
            Status::Fail => "Failed",
            Status::Pending => "Pending",
            Status::CrossModel => "Cross-model comparison",
        };
        text.push_str(&format!(
            "| {path} | {level} | {target} | {} | {tolerance} | {delta} | {status} | {} |\n",
            escaped(oracle),
            escaped(&markdown_detail(row))
        ));
    }
    text
}

/// Replaces the generated region while preserving the surrounding documentation.
pub fn update_matrix(path: &Path, rows: &[Row], write: bool) -> Result<(), String> {
    let open = "<!-- validation-matrix:start -->\n";
    let close = "<!-- validation-matrix:end -->";
    let previous = fs::read_to_string(path).map_err(|err| err.to_string())?;
    let (head, rest) = previous
        .split_once(open)
        .ok_or("marque d’ouverture de matrice absente")?;
    let (_, tail) = rest
        .split_once(close)
        .ok_or("marque de fermeture de matrice absente")?;
    let generated = format!("{head}{open}{}\n{close}{tail}", markdown(rows));
    if write {
        fs::write(path, generated).map_err(|err| err.to_string())?;
    } else if previous != generated {
        return Err("matrice de validation à régénérer".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn example_case() -> Case {
        serde_json::from_value(json!({
          "schema":"validation-case/v1", "id":"test", "level":"V1", "kind":"steady", "input":{},
          "comparisons":[
            {"path":"/nodes/a/pressure_pa_abs", "absolute_tolerance": 0.0, "relative_tolerance": 1e-8},
            {"path":"/edges/ab/mass_flow_kg_s", "absolute_tolerance":1e-10, "relative_tolerance":0.0}
          ]
        })).unwrap()
    }

    fn example_result(tool: &str, p: f64, flow: f64) -> Output {
        serde_json::from_value(json!({
            "schema":"validation-output/v1", "case_id":"test",
            "provenance":{"tool":tool,"version":"1","generated_on":"2026-12-04","command":"test","input_sha256":"test"},
            "results":{"nodes":{"a":{"pressure_pa_abs":p}},"edges":{"ab":{"mass_flow_kg_s":flow}}}
        })).unwrap()
    }

    #[test]
    fn cold_iteration_budget_is_a_separate_v4_gate() {
        let mut case = example_case();
        case.level = Level::V4;
        let reference = example_result("pandapipes", 5e6, 0.0);
        let observations = example_result("solver", 5e6, 0.0).results;
        for id in L4_COLD_V4_CASES {
            case.id = id.into();
            let at_limit = compare_cold_hydraulics(&case, &reference, &observations, 15);
            assert_eq!(at_limit.cold_newton_iterations, Some(15));
            assert!(!at_limit.fails_gate(false));

            let over_limit = compare_cold_hydraulics(&case, &reference, &observations, 16);
            assert_eq!(over_limit.cold_newton_iterations, Some(16));
            assert_eq!(over_limit.cause, Cause::IterationBudgetExceeded);
            assert!(over_limit.fails_gate(true));
            assert!(over_limit.fields.iter().all(|field| field.passed));
        }

        case.id = "v4_pandapipes_three_nodes".into();
        let other = compare_cold_hydraulics(&case, &reference, &observations, 16);
        assert!(other.cold_newton_iterations.is_none());
        assert!(!other.fails_gate(false));
    }

    #[test]
    fn four_gaslib_v4_cases_run_cold_within_the_iteration_budget() {
        let cases =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/science/validation/cases");
        for id in L4_COLD_V4_CASES {
            let rows = run_case(&cases.join(id), None);
            let row = rows.iter().find(|row| row.target == "GazFlow").unwrap();
            assert_eq!(row.status, Status::Pass, "{id}: {}", row.detail);
            assert!(
                row.cold_newton_iterations
                    .is_some_and(|count| count <= MAX_COLD_ITERATIONS),
                "{id}: {}",
                row.detail
            );
        }
    }

    #[test]
    fn heos_grid_checks_gerg_against_nist_and_keeps_all_secondary_differences() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../docs/science/validation/cases/v2_coolprop_heos");
        let rows = run_case(&dir, None);
        assert_eq!(rows.len(), 2);
        let primary = &rows[0];
        let secondary = &rows[1];
        assert_eq!(primary.status, Status::Pass, "{}", primary.detail);
        assert_eq!(primary.fields.len(), 189);
        assert!(
            primary
                .fields
                .iter()
                .all(|f| f.passed && f.tolerance == 1e-6 * f.reference.abs())
        );
        assert_eq!(secondary.status, Status::CrossModel);
        assert_eq!(secondary.fields.len(), primary.fields.len());
        assert_eq!(secondary.fields.iter().filter(|f| !f.passed).count(), 10);
        assert!(
            secondary
                .fields
                .iter()
                .any(|f| f.path.ends_with("/joule_thomson_k_pa") && !f.passed)
        );
    }

    #[test]
    fn comparison_checks_relative_pressure_and_absolute_zero_flow() {
        let case = example_case();
        let reference = example_result("analytic", 5e6, 0.0);
        let actual = example_result("solver", 5e6 + 0.02, 0.5e-10);
        let pass = compare(&case, "GazFlow", &reference, &actual);
        assert_eq!(pass.status, Status::Pass);
        assert_eq!(pass.fields[1].relative_error, None);
        let actual = example_result("solver", 5e6 + 0.06, 2e-10);
        let fail = compare(&case, "GazFlow", &reference, &actual);
        assert_eq!(fail.cause, Cause::ToleranceExceeded);
        assert_eq!(fail.fields.iter().filter(|v| !v.passed).count(), 2);
        assert!(fail.fails_gate(true));
    }

    #[test]
    fn missing_solver_policy_does_not_hide_reported_failures() {
        let case = example_case();
        let missing = report(
            &case,
            "GazFlow",
            "test",
            Status::Fail,
            Cause::NoSolver,
            String::new(),
        );
        assert!(missing.fails_gate(false));
        assert!(!missing.fails_gate(true));
        let pending = report(
            &case,
            "GazFlow",
            "test",
            Status::Pending,
            Cause::NoSolver,
            String::new(),
        );
        assert!(!pending.fails_gate(false));
        let stale = report(
            &case,
            "GazFlow",
            "test",
            Status::Fail,
            Cause::InvalidOutput,
            String::new(),
        );
        assert!(stale.fails_gate(true));
    }

    #[test]
    fn malformed_pointer_and_reference_reuse_are_rejected() {
        assert!(valid_pointer("/name~0with~1slash"));
        assert!(!valid_pointer("/name~2with~1slash"));
        assert!(!valid_pointer("name~1with~1slash"));
        let reference = example_result("analytic", 5e6, 0.0);
        assert_eq!(
            compare(&example_case(), "GazFlow", &reference, &reference).cause,
            Cause::InvalidOutput
        );
    }
}
