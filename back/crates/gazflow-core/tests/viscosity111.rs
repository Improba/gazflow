use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::transport::{TransportError, ViscosityModel, muzny_normal_hydrogen};
use gazflow_core::result::Fingerprint;
use gazflow_core::units::{Pressure, Temperature};
use serde::Serialize;
use serde_json::{Value, json};

const BETKEN: &str =
    include_str!("../../../../docs/science/validation/viscosity107/measurements.csv");
const OWUNA: &str = include_str!("../../../../docs/science/validation/viscosity111/owuna.csv");
const HYDROGEN: Composition = Composition::pure(Component::Hydrogen);

#[test]
fn muzny_restricts_composition_temperature_and_density() {
    let evaluate = |t, rho, gas: &Composition| {
        muzny_normal_hydrogen(Temperature::from_kelvin(t).unwrap(), rho, gas)
    };
    // Muzny et al., p. 975. Check the public SI conversion close to the
    // 298.15 K dilute limit, to half the last digit of 8.8997 µPa·s.
    let dilute = evaluate(298.15, 1e-8, &HYDROGEN).unwrap();
    assert!((dilute - 8.8997e-6).abs() <= 5e-11);
    for gas in [
        Composition::pure(Component::Methane),
        Composition::methane_hydrogen(1.0 - f64::EPSILON).unwrap(),
        // Composition accepts round-off in the sum. A trace accompanying
        // a unit H₂ fraction must still be rejected.
        Composition::from_components([
            (Component::Hydrogen, 1.0),
            (Component::Nitrogen, f64::EPSILON),
        ])
        .unwrap(),
    ] {
        assert_eq!(
            evaluate(300.0, 5.0, &gas),
            Err(TransportError::NormalHydrogenRequired)
        );
    }
    for rho in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        assert_eq!(
            evaluate(300.0, rho, &HYDROGEN),
            Err(TransportError::InvalidDensity)
        );
    }
    for (t, rho) in [(199.99, 1.0), (400.01, 1.0), (300.0, 25.01)] {
        assert_eq!(
            evaluate(t, rho, &HYDROGEN),
            Err(TransportError::MuznyOutsideDomain)
        );
    }
    for t in [200.0, 400.0] {
        for rho in [1e-8, 25.0] {
            assert!(evaluate(t, rho, &HYDROGEN).unwrap() > 0.0);
        }
    }
}

#[derive(Serialize)]
struct Score {
    prediction_u_pa_s: f64,
    error_u_pa_s: f64,
    error_percent: f64,
    error_over_uncertainty: f64,
    within_uncertainty: bool,
    reynolds_change_percent: f64,
}

fn score(prediction_pa_s: f64, measured: f64, uncertainty: f64) -> Score {
    let prediction = prediction_pa_s * 1e6;
    let error = prediction - measured;
    Score {
        prediction_u_pa_s: prediction,
        error_u_pa_s: error,
        error_percent: 100.0 * error / measured,
        error_over_uncertainty: error / uncertainty,
        within_uncertainty: error.abs() <= uncertainty,
        reynolds_change_percent: 100.0 * (measured / prediction - 1.0),
    }
}

#[derive(Serialize)]
struct Observation<'a> {
    id: &'a str,
    density_kg_m3: f64,
    lennard_jones: Score,
    muzny: Score,
}

fn summary<'a>(
    rows: &[Observation<'a>],
    select: impl for<'r> Fn(&'r Observation<'a>) -> &'r Score,
) -> Value {
    let mean = |metric: fn(&Score) -> f64| {
        rows.iter().map(|r| metric(select(r))).sum::<f64>() / rows.len() as f64
    };
    let worst = |metric: fn(&Score) -> f64| {
        let row = rows
            .iter()
            .max_by(|a, b| metric(select(a)).abs().total_cmp(&metric(select(b)).abs()))
            .unwrap();
        json!({"id": row.id, "signed": metric(select(row))})
    };
    json!({
        "within_uncertainty": rows.iter().filter(|r| select(r).within_uncertainty).count(),
        "mean_error_u_pa_s": mean(|s| s.error_u_pa_s),
        "mean_error_percent": mean(|s| s.error_percent),
        "mean_absolute_relative_error_percent": mean(|s| s.error_percent.abs()),
        "worst_u_pa_s": worst(|s| s.error_u_pa_s),
        "worst_percent": worst(|s| s.error_percent),
        "worst_over_uncertainty": worst(|s| s.error_over_uncertainty),
        "worst_reynolds_change_percent": worst(|s| s.reynolds_change_percent),
    })
}

fn compare(
    csv: &str,
    expected_sha256: &str,
    expected_count: usize,
    expected_blends: usize,
) -> Value {
    let hash = Fingerprint::from_bytes(csv.as_bytes());
    assert_eq!(hash.as_str(), expected_sha256);
    let mixture = Composition::from_components([
        (Component::Hydrogen, 0.896_111),
        (Component::Methane, 0.103_889),
    ])
    .unwrap();
    let mut rejected = 0;
    let mut rows = Vec::new();
    for line in csv.lines().skip(1) {
        let fields: Vec<_> = line.split(',').collect();
        let [id, table, _, t, p, measured, uncertainty] = fields.as_slice() else {
            panic!("invalid row {line}");
        };
        let gas = match *table {
            "10" | "6" => &HYDROGEN,
            "12" => &mixture,
            _ => panic!("unexpected source table {table}"),
        };
        let model = ViscosityModel::from_composition(gas);
        assert_eq!(model, ViscosityModel::LennardJones);
        let temperature = Temperature::from_kelvin(t.parse().unwrap()).unwrap();
        let pressure = Pressure::from_pascals(p.parse::<f64>().unwrap() * 1e6).unwrap();
        let density = Gerg2008
            .evaluate(pressure, temperature, gas)
            .unwrap()
            .values
            .density_kg_m3;
        let candidate = muzny_normal_hydrogen(temperature, density, gas);
        if *table == "12" {
            assert_eq!(
                candidate,
                Err(TransportError::NormalHydrogenRequired),
                "{id}"
            );
            rejected += 1;
            continue;
        }
        let measured = measured.parse().unwrap();
        let uncertainty = uncertainty.parse().unwrap();
        let baseline = model.evaluate(temperature, density, gas).unwrap();
        rows.push(Observation {
            id,
            density_kg_m3: density,
            lennard_jones: score(baseline, measured, uncertainty),
            muzny: score(candidate.unwrap(), measured, uncertainty),
        });
    }
    assert_eq!(rejected, expected_blends);
    assert_eq!(rows.len(), expected_count);
    json!({
        "input_sha256": hash,
        "mixtures_rejected": rejected,
        "pure_hydrogen_count": rows.len(),
        "lennard_jones": summary(&rows, |r| &r.lennard_jones),
        "muzny": summary(&rows, |r| &r.muzny),
        "rows": rows,
    })
}

#[test]
fn muzny_against_capillary_measurements() {
    let results = json!({
        "eos": "GERG-2008",
        "betken": compare(BETKEN, "bb6d0fb36d1ce3addad99462fcc271453920a4e36dd88a1bed868653a0e585d8", 18, 18),
        "owuna": compare(OWUNA, "8860ae16e34aca98dfa6cc773e95b610e7ac7920fdab8e5b6c4f7d12b6012e2f", 12, 0),
    });
    println!("VISCOSITY111 {results}");
}
