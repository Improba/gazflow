//! Laboratory comparison fixed in docs/science/validation/density108/protocol.md.
use gazflow_core::gas::composition::Composition;
use gazflow_core::gas::eos::{Eos, Gerg2008, GergRange};
use gazflow_core::result::Fingerprint;
use gazflow_core::units::{Pressure, Temperature};
use serde::Serialize;

const DATA: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../docs/science/validation/density108/owuna.csv"
));

#[derive(Serialize)]
struct Comparison {
    table: usize,
    row: usize,
    x_h2: f64,
    temperature_k: f64,
    pressure_mpa_abs: f64,
    measured_kg_m3: f64,
    uc_kg_m3: f64,
    predicted_kg_m3: f64,
    signed_error_kg_m3: f64,
    signed_error_percent: f64,
    abs_error_over_uc: f64,
}

fn compare(line: &str) -> Comparison {
    let fields = line.split(',').collect::<Vec<_>>();
    let [table, row, x, t, p, rho, u] = fields.as_slice() else {
        panic!("Malformed measurement: {line}");
    };
    let x_h2 = x.parse().unwrap();
    let temperature_k = t.parse().unwrap();
    let pressure_mpa_abs: f64 = p.parse().unwrap();
    let measured_kg_m3: f64 = rho.parse().unwrap();
    let uc_kg_m3: f64 = u.parse().unwrap();
    let gas = Composition::methane_hydrogen(x_h2).unwrap();
    let pressure = Pressure::from_pascals(pressure_mpa_abs * 1e6).unwrap();
    let temperature = Temperature::from_kelvin(temperature_k).unwrap();
    let range = if pressure_mpa_abs <= 35.0 {
        GergRange::Normal
    } else {
        GergRange::Extended
    };
    assert_eq!(Gerg2008::range(pressure, temperature), range, "{line}");
    let predicted_kg_m3 = Gerg2008
        .evaluate(pressure, temperature, &gas)
        .unwrap_or_else(|e| panic!("{line}: {e}"))
        .values
        .density_kg_m3;
    assert!(
        predicted_kg_m3.is_finite() && predicted_kg_m3 > 0.0,
        "{line}"
    );
    let signed_error_kg_m3 = predicted_kg_m3 - measured_kg_m3;
    Comparison {
        table: table.parse().unwrap(),
        row: row.parse().unwrap(),
        x_h2,
        temperature_k,
        pressure_mpa_abs,
        measured_kg_m3,
        uc_kg_m3,
        predicted_kg_m3,
        signed_error_kg_m3,
        signed_error_percent: 100.0 * signed_error_kg_m3 / measured_kg_m3,
        abs_error_over_uc: signed_error_kg_m3.abs() / uc_kg_m3,
    }
}

fn report(rows: &[Comparison], label: &str, n: usize, include: impl Fn(&Comparison) -> bool) {
    let group: Vec<_> = rows.iter().filter(|r| include(r)).collect();
    assert_eq!(group.len(), n, "{label}");
    let bias = group.iter().map(|r| r.signed_error_percent).sum::<f64>() / n as f64;
    let mut absolute: Vec<_> = group.iter().map(|r| r.signed_error_percent.abs()).collect();
    absolute.sort_by(f64::total_cmp);
    let p95 = absolute[(95 * n).div_ceil(100) - 1];
    let worst_percent = absolute[n - 1];
    let worst_si = group
        .iter()
        .map(|r| r.signed_error_kg_m3.abs())
        .fold(0.0, f64::max);
    let worst_ratio = group
        .iter()
        .map(|r| r.abs_error_over_uc)
        .fold(0.0, f64::max);
    let outside = group
        .iter()
        .filter(|r| r.signed_error_kg_m3.abs() > r.uc_kg_m3)
        .count();
    println!(
        "{label}: n={n}, bias_pct={bias:+.6}, p95_pct={p95:.6}, max_pct={worst_percent:.6}, \
         max_kg_m3={worst_si:.6}, max_ratio={worst_ratio:.6}, outside={outside}"
    );
}

#[test]
fn gerg_against_owuna_densities() {
    let data = DATA.replace("\r\n", "\n");
    assert_eq!(
        Fingerprint::from_bytes(data.as_bytes()).as_str(),
        "da68093e602e36ef41eccbe6d793159aab240bfd93a1eebfe3c340f893865731"
    );
    let rows: Vec<_> = data.lines().skip(1).map(compare).collect();
    println!("DENSITY108 {}", serde_json::to_string(&rows).unwrap());
    // Measurement discrepancies are evidence to report, separate from software acceptance.
    report(&rows, "all", 305, |_| true);
    for (table, count) in [(10, 80), (11, 91), (12, 134)] {
        report(&rows, &format!("table {table}"), count, |r| {
            r.table == table
        });
    }
    for (lo, hi, count) in [(0, 5, 37), (5, 12, 59), (12, 35, 114), (35, 70, 95)] {
        report(&rows, &format!("({lo}, {hi}] MPa"), count, |r| {
            f64::from(lo) < r.pressure_mpa_abs && r.pressure_mpa_abs <= f64::from(hi)
        });
    }
    report(&rows, "prediction up to 12 MPa", 96, |r| {
        r.pressure_mpa_abs <= 12.0
    });
}
