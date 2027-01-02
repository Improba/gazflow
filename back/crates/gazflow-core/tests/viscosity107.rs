use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::transport::ViscosityModel;
use gazflow_core::result::Fingerprint;
use gazflow_core::units::{Pressure, Temperature};
use serde::Serialize;
use serde_json::{Value, json};

const MEASUREMENTS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../docs/science/validation/viscosity107/measurements.csv"
));
const HEADER: &str = "id,source_table,source_row,temperature_k,pressure_mpa_abs,viscosity_u_pa_s,expanded_uncertainty_u_pa_s";
const POINTS_PER_COHORT: usize = 18;
const PASCALS_PER_MEGAPASCAL: f64 = 1e6;
const PASCAL_SECONDS_PER_MICROPASCAL_SECOND: f64 = 1e-6;

#[derive(Serialize)]
struct Measurement<'a> {
    id: &'a str,
    source_table: u8,
    source_row: usize,
    temperature_k: f64,
    pressure_mpa_abs: f64,
    viscosity_u_pa_s: f64,
    expanded_uncertainty_u_pa_s: f64,
}

impl<'a> Measurement<'a> {
    fn parse(line: &'a str, expected_table: u8, expected_row: usize) -> Self {
        let fields: Vec<_> = line.split(',').collect();
        let [
            id,
            table,
            row,
            temperature,
            pressure,
            viscosity,
            uncertainty,
        ] = fields.as_slice()
        else {
            panic!("expected seven fields in {line:?}");
        };
        let source_table = table.parse().expect("invalid source table");
        let source_row = row.parse().expect("invalid source row");
        assert_eq!(source_table, expected_table, "{id}");
        assert_eq!(source_row, expected_row, "{id}");
        assert_eq!(*id, format!("t{expected_table}-{expected_row:02}"));

        let positive = |text: &str| {
            let value: f64 = text.parse().expect("invalid measurement field");
            assert!(value.is_finite() && value > 0.0, "{id}: {text}");
            value
        };
        Self {
            id,
            source_table,
            source_row,
            temperature_k: positive(temperature),
            pressure_mpa_abs: positive(pressure),
            viscosity_u_pa_s: positive(viscosity),
            expanded_uncertainty_u_pa_s: positive(uncertainty),
        }
    }

    fn compare(self, gas: &Composition, model: ViscosityModel) -> Comparison<'a> {
        let pressure = Pressure::from_pascals(self.pressure_mpa_abs * PASCALS_PER_MEGAPASCAL)
            .expect("invalid absolute pressure");
        let temperature =
            Temperature::from_kelvin(self.temperature_k).expect("invalid temperature");
        let density_kg_m3 = Gerg2008
            .evaluate(pressure, temperature, gas)
            .unwrap_or_else(|error| panic!("{}: GERG-2008: {error}", self.id))
            .values
            .density_kg_m3;
        let predicted_pa_s = model
            .evaluate(temperature, density_kg_m3, gas)
            .unwrap_or_else(|error| panic!("{}: viscosity: {error}", self.id));
        let measured_pa_s = self.viscosity_u_pa_s * PASCAL_SECONDS_PER_MICROPASCAL_SECOND;
        let uncertainty_pa_s =
            self.expanded_uncertainty_u_pa_s * PASCAL_SECONDS_PER_MICROPASCAL_SECOND;
        let error_pa_s = predicted_pa_s - measured_pa_s;
        Comparison {
            measurement: self,
            predicted_u_pa_s: predicted_pa_s / PASCAL_SECONDS_PER_MICROPASCAL_SECOND,
            signed_error_u_pa_s: error_pa_s / PASCAL_SECONDS_PER_MICROPASCAL_SECOND,
            signed_error_percent: 100.0 * error_pa_s / measured_pa_s,
            signed_error_over_uncertainty: error_pa_s / uncertainty_pa_s,
            within_expanded_uncertainty: error_pa_s.abs() <= uncertainty_pa_s,
        }
    }
}

#[derive(Serialize)]
struct Comparison<'a> {
    #[serde(flatten)]
    measurement: Measurement<'a>,
    predicted_u_pa_s: f64,
    signed_error_u_pa_s: f64,
    signed_error_percent: f64,
    signed_error_over_uncertainty: f64,
    within_expanded_uncertainty: bool,
}

fn largest_residual(rows: &[Comparison<'_>], residual: impl Fn(&Comparison<'_>) -> f64) -> Value {
    let row = rows
        .iter()
        .max_by(|a, b| residual(a).abs().total_cmp(&residual(b).abs()))
        .expect("cohort must have observations");
    json!({ "id": row.measurement.id, "signed": residual(row) })
}

fn summarize(rows: &[Comparison<'_>]) -> Value {
    let count = rows.len();
    let within = rows
        .iter()
        .filter(|row| row.within_expanded_uncertainty)
        .count();
    let bias_u_pa_s = rows.iter().map(|row| row.signed_error_u_pa_s).sum::<f64>() / count as f64;
    let bias_percent = rows.iter().map(|row| row.signed_error_percent).sum::<f64>() / count as f64;
    let mean_absolute_relative_error_percent = rows
        .iter()
        .map(|row| row.signed_error_percent.abs())
        .sum::<f64>()
        / count as f64;
    json!({
        "count": count,
        "within_expanded_uncertainty": within,
        "exceeds_expanded_uncertainty": count - within,
        "mean_signed_error_u_pa_s": bias_u_pa_s,
        "mean_signed_error_percent": bias_percent,
        "mean_absolute_relative_error_percent": mean_absolute_relative_error_percent,
        "worst_u_pa_s": largest_residual(rows, |row| row.signed_error_u_pa_s),
        "worst_percent": largest_residual(rows, |row| row.signed_error_percent),
        "worst_over_uncertainty": largest_residual(rows, |row| row.signed_error_over_uncertainty),
    })
}

#[test]
fn viscosity107_measured_capillary_comparison() {
    let mixture = Composition::from_components([
        (Component::Hydrogen, 0.896_111),
        (Component::Methane, 0.103_889),
    ])
    .expect("valid Table 2 binary composition");
    let control = Composition::pure(Component::Hydrogen);
    let mut lines = MEASUREMENTS.lines();
    assert_eq!(lines.next(), Some(HEADER));
    let cohorts: Vec<Value> = [(12, &mixture), (10, &control)]
        .into_iter()
        .map(|(table, gas)| {
            let model = ViscosityModel::from_composition(gas);
            assert_eq!(model, ViscosityModel::LennardJones);
            let rows: Vec<_> = (1..=POINTS_PER_COHORT)
                .map(|row| {
                    let line = lines
                        .next()
                        .unwrap_or_else(|| panic!("missing Table {table} row {row}"));
                    Measurement::parse(line, table, row).compare(gas, model)
                })
                .collect();
            json!({
                "source_table": table,
                "hydrogen_mole_fraction": gas.fraction(Component::Hydrogen),
                "methane_mole_fraction": gas.fraction(Component::Methane),
                "viscosity_model": model,
                "summary": summarize(&rows),
                "rows": rows,
            })
        })
        .collect();
    assert_eq!(lines.next(), None, "unexpected extra measurement rows");
    println!(
        "VISCOSITY107 {}",
        json!({
            "input_sha256": Fingerprint::from_bytes(MEASUREMENTS.as_bytes()),
            "eos": "GERG-2008",
            "expanded_uncertainty_coverage_factor": 2,
            "cohorts": cohorts,
        })
    );
}
