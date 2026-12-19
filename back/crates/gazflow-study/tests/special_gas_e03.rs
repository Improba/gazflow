//! E03 / R18. Test measurements separately from alternative equations.
use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::{Eos, IdealGas},
    },
    result::Fingerprint,
    units::{Pressure, Temperature},
};
use gazflow_study::special_gas::{Properties, Refusal, evaluate};
use serde::Deserialize;
use serde_json::json;

const H2: &str = include_str!("../../../../docs/science/validation/special-gas/e03/h2.csv");
const CO2: &str = include_str!("../../../../docs/science/validation/special-gas/e03/co2.csv");
const HEOS: &str = include_str!("../../../../docs/science/validation/special-gas/e03/grid.json");
const MAX_RELATIVE: f64 = 0.005;

fn point(gas: Component, t: f64, p: f64) -> Result<Properties, Refusal> {
    evaluate(
        &Composition::pure(gas),
        Pressure::from_pascals(p).unwrap(),
        Temperature::from_kelvin(t).unwrap(),
    )
}

#[derive(Default)]
struct Errors {
    relative: Vec<f64>,
    beyond_uncertainty: usize,
}

impl Errors {
    fn add(&mut self, value: f64, reference: f64, uncertainty: Option<f64>) {
        assert!(reference.is_finite() && reference > 0.0 && value.is_finite() && value > 0.0);
        let difference = value - reference;
        if let Some(u) = uncertainty {
            assert!(u.is_finite() && u > 0.0);
            self.beyond_uncertainty += usize::from(difference.abs() > u);
        }
        self.relative.push(difference / reference);
    }

    fn check(&mut self, label: &str, count: usize, measured: bool) {
        assert_eq!(self.relative.len(), count);
        let bias = self.relative.iter().sum::<f64>() / count as f64;
        self.relative.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        let p95 = self.relative[(95 * count).div_ceil(100) - 1].abs();
        let max = self.relative[count - 1].abs();
        let outside = if measured {
            self.beyond_uncertainty.to_string()
        } else {
            "n/a".into()
        };
        eprintln!(
            "E03 {label} n={count} bias={bias:.9} p95={p95:.9} max={max:.9} outside_U={outside}"
        );
        assert!(max <= MAX_RELATIVE, "{label}: {max}");
    }
}

fn laboratory(csv: &str, fluid: Component, header: &str, count: usize) {
    let mut rows = csv.lines();
    assert_eq!(rows.next(), Some(header));
    let (series, pressure_scale) = match fluid {
        Component::Hydrogen => ("h2_density", 1e6),
        Component::CarbonDioxide => ("co2_sound_speed", 1e3),
        _ => unreachable!(),
    };
    eprintln!(
        "E03_SOURCE {}",
        json!({
            "series": series,
            "count": count,
            "csv_sha256": Fingerprint::from_bytes(csv.as_bytes()),
        })
    );
    let mut errors = Errors::default();
    let mut campaigns: [Errors; 2] = Default::default();
    for (index, row) in rows.enumerate() {
        let [temperature, pressure, value, u]: [f64; 4] = row
            .split(',')
            .map(|x| x.parse::<f64>().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let state = point(fluid, temperature, pressure * pressure_scale).unwrap();
        let (actual, uncertainty) = if fluid == Component::Hydrogen {
            (state.density_kg_m3, u * value / 100.0)
        } else {
            (state.speed_of_sound_m_s, u)
        };
        eprintln!(
            "E03_POINT {}",
            json!({
                "series": series,
                "observation": index + 1,
                "temperature_k": state.temperature_k.kelvin(),
                "pressure_pa_abs": state.pressure_pa_abs.pascals(),
                "measured": value,
                "expanded_uncertainty": uncertainty,
                "calculated": actual,
            })
        );
        errors.add(actual, value, Some(uncertainty));
        if fluid == Component::Hydrogen {
            campaigns[usize::from(index >= 101)].add(actual, value, Some(uncertainty));
        }
    }
    errors.check(header, count, true);
    if fluid == Component::Hydrogen {
        campaigns[0].check("H2 2026", 101, true);
        campaigns[1].check("H2 2024 recalibrated", 50, true);
    }
}

#[test]
fn normal_hydrogen_mass_density_soba_span() {
    laboratory(
        H2,
        Component::Hydrogen,
        "temperature_k,pressure_mpa,density_kg_m3,u_relative_percent",
        151,
    );
}

#[test]
fn carbon_dioxide_sound_speed_liu_et_al() {
    laboratory(
        CO2,
        Component::CarbonDioxide,
        "temperature_k,pressure_kpa,speed_m_s,u_m_s",
        74,
    );
}

#[derive(Deserialize)]
struct Grid {
    version: String,
    backend: String,
    co2_psat_260k_pa: f64,
    points: Vec<Reference>,
}

#[derive(Deserialize)]
struct Reference {
    fluid: String,
    t_k: f64,
    p_pa: f64,
    phase: String,
    density_kg_m3: f64,
    cp_j_kg_k: f64,
    speed_of_sound_m_s: f64,
}

#[test]
fn independent_heos_density_heat_capacity_and_sound_speed_by_fluid() {
    let grid: Grid = serde_json::from_str(HEOS).unwrap();
    assert_eq!(grid.version, "8.1.0");
    assert_eq!(grid.backend, "HEOS");
    assert!((2.4e6..2.5e6).contains(&grid.co2_psat_260k_pa));
    let mut rows = grid.points.iter();
    for (name, fluid, temperatures, pressures) in [
        (
            "Hydrogen",
            Component::Hydrogen,
            [250., 275., 300., 350., 400.],
            [1e5, 1e6, 5e6, 10e6, 15e6, 21e6],
        ),
        (
            "CarbonDioxide",
            Component::CarbonDioxide,
            [260., 275., 300., 320., 350.],
            [1e5, 250e3, 500e3, 750e3, 1e6, 1.1e6],
        ),
    ] {
        let mut by_phase: [[Errors; 3]; 2] = Default::default();
        let phases = if fluid == Component::Hydrogen {
            [("supercritical_gas", 10), ("supercritical", 20)]
        } else {
            [("gas", 18), ("supercritical_gas", 12)]
        };
        for t in temperatures {
            for p in pressures {
                let reference = rows.next().unwrap();
                assert_eq!(
                    (reference.fluid.as_str(), reference.t_k, reference.p_pa),
                    (name, t, p)
                );
                let phase = usize::from(if fluid == Component::Hydrogen {
                    p > 1.2964e6
                } else {
                    t > 304.1282
                });
                assert_eq!(reference.phase, phases[phase].0);
                let errors = &mut by_phase[phase];
                let values = point(fluid, t, p).unwrap();
                errors[0].add(values.density_kg_m3, reference.density_kg_m3, None);
                errors[1].add(values.cp_j_kg_k, reference.cp_j_kg_k, None);
                errors[2].add(
                    values.speed_of_sound_m_s,
                    reference.speed_of_sound_m_s,
                    None,
                );
            }
        }
        for ((phase, count), errors) in phases.into_iter().zip(&mut by_phase) {
            for (error, quantity) in errors.iter_mut().zip(["density", "cp", "speed"]) {
                error.check(&format!("HEOS {name} {phase} {quantity}"), count, false);
            }
        }
    }
    assert!(rows.next().is_none());
}

#[test]
fn refuses_critical_phase_risk_and_every_unsupported_side_without_extrapolation() {
    use Component::{CarbonDioxide as Co2, Hydrogen as H2};
    for (gas, t, p) in [(Co2, 304.1282, 7.3773e6), (H2, 33.1443, 1.296e6)] {
        assert!(matches!(
            point(gas, t, p),
            Err(Refusal::NearCritical { .. })
        ));
    }
    for (gas, t, p) in [
        (Co2, 260., 2.419e6),
        (Co2, 290., 6.0e6),
        (Co2, 180., 1e5),
        (H2, 20., 1e5),
    ] {
        assert!(matches!(point(gas, t, p), Err(Refusal::PhaseRisk { .. })));
    }
    for (gas, t, p) in [
        (Co2, 259.999, 1e5),
        (Co2, 350.001, 1e5),
        (Co2, 300., 99999.),
        (Co2, 300., 1100001.),
        (H2, 249.999, 1e5),
        (H2, 400.001, 1e5),
        (H2, 300., 99999.),
        (H2, 300., 21000001.),
    ] {
        assert!(matches!(
            point(gas, t, p),
            Err(Refusal::OutsideRange { .. })
        ));
    }
}

#[test]
fn rejects_impure_gas_including_trace_amounts_and_unsupported_fluids() {
    for composition in [
        Composition::pure(Component::Methane),
        Composition::methane_hydrogen(0.9).unwrap(),
        Composition::methane_hydrogen(1.0 - 1e-14).unwrap(),
        Composition::from_components([(Component::CarbonDioxide, 1.0), (Component::Water, 1e-13)])
            .unwrap(),
    ] {
        assert!(matches!(
            evaluate(
                &composition,
                Pressure::from_pascals(1e5).unwrap(),
                Temperature::from_kelvin(300.).unwrap()
            ),
            Err(Refusal::Composition)
        ));
    }
}

#[test]
fn ideal_gas_limit_checks_mass_basis_independently_for_both_molar_masses() {
    let t = Temperature::from_kelvin(300.).unwrap();
    let p = Pressure::from_pascals(500000.).unwrap();
    for (gas, molar_mass, cp) in [
        (Component::Hydrogen, 0.00201588, 14300.),
        (Component::CarbonDioxide, 0.0440095, 850.),
    ] {
        let r = 8.314_462_618_153_24 / molar_mass;
        let v = IdealGas::new(cp)
            .unwrap()
            .evaluate(p, t, &Composition::pure(gas))
            .unwrap()
            .values;
        assert!((v.density_kg_m3 * r * t.kelvin() - p.pascals()).abs() < 1e-8);
        assert!((v.cp_j_kg_k - cp).abs() < 1e-10);
        let speed: f64 = cp / (cp - r) * r * t.kelvin();
        assert!((v.speed_of_sound_m_s - speed.sqrt()).abs() < 1e-8);
    }
}
