//! Thermal refinement with a fixed transport time grid and a separate RK4 circuit.
use std::{collections::BTreeMap, f64::consts::PI};

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::{Eos, EosError, EosState, IdealGas},
    },
    network::Network,
    quality::{
        batches::{Batch, BatchColumn},
        transport::{
            PipeThermalCell, PipeThermalForcing, ThermalPhase, ThermalTransportBalance,
            TransportFlows, TransportState,
        },
    },
    thermal::{
        multilayer::{Annulus, Input, TimeIntegration},
        radial::DynamicThermalInput,
    },
    units::{Pressure, Temperature},
};
use serde_json::json;

const GAS: [f64; 3] = [330.0, 295.0, 280.0];
const SOLID: [f64; 2] = [301.0, 287.0];
const MASS: [f64; 3] = [0.5, 1.0, 0.5];
const RATE: [f64; 2] = [50.0, -30.0];
const FAR: f64 = 286.0;
const AREA: f64 = PI * 0.3 * 0.3;
const CP: f64 = 2200.0;

// Synthetic thermo-caloric law at fixed pressure. Enthalpy inversion and cp
// refresh are both exercised even though parcel motion is disabled here.
struct VariableCp;
impl Eos for VariableCp {
    fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        composition: &Composition,
    ) -> Result<EosState, EosError> {
        let delta = temperature.kelvin() - 300.0;
        let mut state =
            IdealGas::new(CP + 4.0 * delta)?.evaluate(pressure, temperature, composition)?;
        state.values.enthalpy_j_kg = CP * temperature.kelvin() + 2.0 * delta.powi(2);
        Ok(state)
    }
}

fn temp(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

fn material() -> Input {
    let annulus = |radius, k, capacity| Annulus {
        outer_radius_m: radius,
        conductivity_w_m_k: k,
        volumetric_capacity_j_m3_k: capacity,
        cells: 1,
    };
    Input {
        inner_radius_m: 0.3,
        gas_film_w_m2_k: 8.0,
        wall: annulus(0.312, 45.0, 3.6e6),
        wall_coating_contact_m2_k_w: 0.001,
        coating: annulus(0.316, 0.4, 1.5e6),
        coating_soil_contact_m2_k_w: 0.003,
        soil: annulus(1.5, 1.6, 2.1e6),
    }
}

struct Fixture<'a> {
    state: TransportState,
    model: DynamicThermalInput,
    phase: ThermalPhase<'a>,
    flows: TransportFlows,
    inlets: BTreeMap<String, Composition>,
}

impl<'a> Fixture<'a> {
    fn new(eos: &'a dyn Eos, gas: [f64; 3], solid: [f64; 2], rate: [f64; 2], scale: f64) -> Self {
        let network: Network = serde_json::from_value(json!({
            "nodes":[{"id":"a","kind":"entry","elevation_m":0},
                     {"id":"b","kind":"exit","elevation_m":0}],
            "edges":[{"kind":"pipe","id":"p","from":"a","to":"b","length_m":2.0,
                      "diameter_m":0.6,"roughness_m":0.00005}]
        }))
        .unwrap();
        let p = Pressure::from_pascals(3e6).unwrap();
        let mix = Composition::pure(Component::Methane);
        let column = BatchColumn::from_batches(
            MASS.into_iter()
                .zip(gas)
                .map(|(mass, k)| Batch::thermal(scale * mass, mix, eos, p, temp(k), 0.0).unwrap()),
        )
        .unwrap();
        let mut state = TransportState::new_thermal(
            &network,
            [("p".into(), column)].into(),
            [("a".into(), mix), ("b".into(), mix)].into(),
            [("a".into(), temp(300.0)), ("b".into(), temp(300.0))].into(),
        )
        .unwrap();
        let mut model = DynamicThermalInput::default();
        model.multilayer.insert("p".into(), material());
        let wall = material().build().unwrap();
        let profiles = solid.map(|k| wall.steady(temp(k), temp(k)).unwrap());
        state
            .initialize_multilayer(&model, [("p".into(), profiles.into())].into())
            .unwrap();
        let flows = TransportFlows {
            element_ports_kg_s: [("p".into(), [0.0; 2])].into(),
            ..Default::default()
        };
        let phase = ThermalPhase {
            eos,
            node_pressure_pa_abs: [("a".into(), p), ("b".into(), p)].into(),
            injection_temperature_k: BTreeMap::new(),
            station_discharge_temperature_k: BTreeMap::new(),
            merge_temperature_tolerance_k: 0.0,
            pipes: [(
                "p".into(),
                PipeThermalForcing {
                    length_m: 2.0,
                    diameter_m: 0.6,
                    transfer_w_m2_k: 0.0,
                    ground: temp(FAR),
                    cells: rate
                        .map(|pressure_rate_pa_s| PipeThermalCell {
                            mass_kg: scale,
                            pressure_pa_abs: p,
                            pressure_rate_pa_s,
                        })
                        .into(),
                },
            )]
            .into(),
        };
        Self {
            state,
            model,
            phase,
            flows,
            inlets: BTreeMap::new(),
        }
    }

    fn advance(&mut self, seconds: f64) -> ThermalTransportBalance {
        let (mass, heat) = self
            .state
            .advance_thermal_dynamic(&self.flows, &self.inlets, seconds, &self.phase, &self.model)
            .unwrap();
        assert!(mass.mass_residual_kg().abs() < 1e-10);
        assert!(
            mass.component_residual_moles()
                .iter()
                .all(|v| v.abs() < 1e-8)
        );
        let layers = heat.multilayer.as_ref().unwrap();
        assert!(heat.enthalpy_residual_j().abs() < 1e-6);
        for q in layers.layer_residuals_j() {
            assert!(q.abs() < 1e-4);
        }
        assert!((heat.enthalpy_residual_j() + layers.residual_j()).abs() < 1e-4);
        heat
    }

    fn temperatures(&self) -> impl Iterator<Item = f64> + '_ {
        let gas = self.state.columns()["p"]
            .parcels()
            .map(|b| b.temperature().unwrap().kelvin());
        let solid = self.state.multilayer_cells()["p"]
            .iter()
            .flat_map(|s| s.temperatures_k().iter().map(|t| t.kelvin()));
        gas.chain(solid)
    }
}

// Three gas parcels, two sets of three solid nodes, four accumulated transfers.
// Every axial cell has length 1 m and is half occupied by its two neighbours.
type Reference = [f64; 13];

fn reference(n: usize) -> [Reference; 4] {
    let half = |a: f64, b: f64, k: f64| (b / a).ln() / (4.0 * PI * k);
    let w = half(0.3, 0.312, 45.0);
    let c = half(0.312, 0.316, 0.4);
    let s = half(0.316, 1.5, 1.6);
    let r = [
        1.0 / (2.0 * PI * 0.3 * 8.0) + w,
        w + 0.001 / (2.0 * PI * 0.312) + c,
        c + 0.003 / (2.0 * PI * 0.316) + s,
        s,
    ];
    let capacities = [
        PI * (0.312_f64.powi(2) - 0.3_f64.powi(2)) * 3.6e6,
        PI * (0.316_f64.powi(2) - 0.312_f64.powi(2)) * 1.5e6,
        PI * (1.5_f64.powi(2) - 0.316_f64.powi(2)) * 2.1e6,
    ];
    let rate = |k: Reference| -> Reference {
        let mut d = [0.0; 13];
        for (j, dp) in RATE.into_iter().enumerate() {
            let wall = 3 + 3 * j;
            let mut incoming = 0.0;
            for i in [j, j + 1] {
                let q = 0.5 * (k[i] - k[wall]) / r[0];
                d[i] += (0.5 * AREA * dp - q) / (MASS[i] * (CP + 4.0 * (k[i] - 300.0)));
                incoming += q;
            }
            d[9] += incoming;
            for i in 0..3 {
                let outside = if i < 2 { k[wall + i + 1] } else { FAR };
                let outgoing = (k[wall + i] - outside) / r[i + 1];
                d[wall + i] = (incoming - outgoing) / capacities[i];
                d[10 + i] += outgoing;
                incoming = outgoing;
            }
        }
        d
    };
    let mut k = [0.0; 13];
    k[..3].copy_from_slice(&GAS);
    k[3..6].fill(SOLID[0]);
    k[6..9].fill(SOLID[1]);
    let dt = 120.0 / n as f64;
    std::array::from_fn(|_| {
        for _ in 0..n {
            let a = rate(k);
            let b = rate(std::array::from_fn(|i| k[i] + dt * a[i] / 2.0));
            let c = rate(std::array::from_fn(|i| k[i] + dt * b[i] / 2.0));
            let d = rate(std::array::from_fn(|i| k[i] + dt * c[i]));
            for i in 0..13 {
                k[i] += dt * (a[i] + 2.0 * (b[i] + c[i]) + d[i]) / 6.0;
            }
        }
        k
    })
}

#[test]
fn second_order_at_fixed_hydraulic_forcing_on_shared_parcels() {
    let independent = reference(960);
    for (coarse, fine) in reference(480).into_iter().zip(independent) {
        for i in 0..13 {
            assert!((coarse[i] - fine[i]).abs() < if i < 9 { 1e-10 } else { 1e-6 });
        }
    }
    let errors = [30.0, 15.0, 7.5].map(|max_step_s| {
        let mut f = Fixture::new(&VariableCp, GAS, SOLID, RATE, 1.0);
        f.model.multilayer_time = Some(TimeIntegration::Sdirk2 { max_step_s });
        let mut maxima = [0.0_f64; 13];
        let mut total: Option<ThermalTransportBalance> = None;
        for (index, expected) in independent.into_iter().enumerate() {
            let heat = f.advance(120.0);
            assert!((heat.pressure_work_j - AREA * RATE.iter().sum::<f64>() * 120.0).abs() < 1e-9);
            if let Some(total) = &mut total {
                assert_eq!(
                    total.multilayer.as_ref().unwrap().final_j,
                    heat.multilayer.as_ref().unwrap().initial_j,
                );
                total.accumulate(heat);
            } else {
                total = Some(heat);
            }
            let layers = total.as_ref().unwrap().multilayer.as_ref().unwrap();
            assert_eq!(
                layers.substeps,
                (index + 1) as u64 * (120.0 / max_step_s) as u64
            );
            assert_eq!(layers.limited_substeps, 0);
            let fluxes = [
                layers.gas_to_wall_j,
                layers.wall_to_coating_j,
                layers.coating_to_soil_j,
                layers.soil_to_far_j,
            ];
            let computed: Vec<_> = f.temperatures().chain(fluxes).collect();
            assert_eq!(computed.len(), 13);
            for i in 0..13 {
                maxima[i] = maxima[i].max((computed[i] - expected[i]).abs());
            }
        }
        eprintln!("thermal dt={max_step_s} s, maxima [9 K, 4 J] {maxima:?}");
        maxima
    });
    for pair in errors.windows(2) {
        for i in 0..13 {
            let order = (pair[0][i] / pair[1][i]).log2();
            assert!(
                (1.85..2.15).contains(&order),
                "channel {i}, order {order}, {errors:?}"
            );
        }
    }
}

#[test]
fn stiff_contact_is_damped_without_clipping_or_excess_heat() {
    let eos = IdealGas::new(CP).unwrap();
    for (gas, slope) in [(&eos as &dyn Eos, 0.0), (&VariableCp, 4.0)] {
        for inlet in [260.0_f64, 330.0] {
            let mut f = Fixture::new(gas, [inlet; 3], [FAR; 2], [0.0; 2], 1e-6);
            f.model.multilayer_time = Some(TimeIntegration::Sdirk2 { max_step_s: 30.0 });
            let layers = f.advance(60.0).multilayer.unwrap();
            assert_eq!(layers.substeps, 2);
            assert!(layers.limited_substeps >= 1);
            let mean_cp = CP + slope * (0.5 * (inlet + FAR) - 300.0);
            assert!((layers.gas_to_wall_j - 2e-6 * mean_cp * (inlet - FAR)).abs() < 1e-7);
            for k in f.temperatures() {
                assert!((k - FAR).abs() < 1e-5);
                assert!((k - FAR) * (inlet - FAR) >= -1e-9);
            }
        }
    }
}

#[test]
fn opposing_fast_modes_cannot_swap_sides_of_a_stationary_wall() {
    let eos = IdealGas::new(CP).unwrap();
    let resistance = 1.0 / (2.0 * PI * 0.3 * 8.0) + (0.312_f64 / 0.3).ln() / (4.0 * PI * 45.0);
    let scale = 30.0 / (7.0 * CP * resistance);
    let gas = [310.0, 262.0, 310.0];
    let mut f = Fixture::new(&eos, gas, [FAR; 2], [0.0; 2], scale);
    f.model.multilayer_time = Some(TimeIntegration::Sdirk2 { max_step_s: 30.0 });
    let layers = f.advance(60.0).multilayer.unwrap();
    assert_eq!(layers.limited_substeps, 2);
    assert!(layers.gas_to_wall_j.abs() < 1e-8);
    let gamma = 1.0 - std::f64::consts::FRAC_1_SQRT_2;
    let unguarded = (1.0 - 7.0 * (1.0 - 2.0 * gamma)) / (1.0 + 7.0 * gamma).powi(2);
    assert!(unguarded < -0.2);
    let retained = 1.0 / ((1.0 + gamma * 7.0) * (1.0 + (1.0 - gamma) * 7.0));
    for (initial, observed) in gas.into_iter().zip(f.temperatures()) {
        let expected = FAR + (initial - FAR) * retained.powi(2);
        assert!((observed - expected).abs() < 1e-10);
    }
    assert!(f.temperatures().skip(3).all(|t| (t - FAR).abs() < 1e-10));

    let mut resolved = Fixture::new(&eos, gas, [FAR; 2], [0.0; 2], scale);
    resolved.model.multilayer_time = Some(TimeIntegration::Sdirk2 { max_step_s: 1.0 });
    let layers = resolved.advance(60.0).multilayer.unwrap();
    assert_eq!(layers.limited_substeps, 0);
    for (initial, observed) in gas.into_iter().zip(resolved.temperatures()) {
        let exact = FAR + (initial - FAR) * (-14.0_f64).exp();
        assert!((observed - exact).abs() < 1e-6);
    }

    // Pressure work can carry a gas from above to below the wall temperature.
    let mut forced = Fixture::new(&eos, [287.0; 3], [FAR; 2], [-2500.0; 2], 1.0);
    forced.model.multilayer_time = f.model.multilayer_time;
    let layers = forced.advance(60.0).multilayer.unwrap();
    assert_eq!(layers.limited_substeps, 0);
    assert!(forced.temperatures().take(3).all(|t| t < FAR));
}

#[test]
fn old_checkpoints_and_uniform_rest_survive_the_new_policy() {
    let eos = IdealGas::new(CP).unwrap();
    let mut f = Fixture::new(&eos, [FAR; 3], [FAR; 2], [0.0; 2], 1.0);
    assert!(
        serde_json::to_value(&f.model)
            .unwrap()
            .get("multilayer_time")
            .is_none()
    );
    let old = serde_json::to_value(f.advance(120.0)).unwrap();
    assert!(old["multilayer"].get("substeps").is_none());
    let _: ThermalTransportBalance = serde_json::from_value(old).unwrap();
    let before = serde_json::to_value(&f.state).unwrap();
    for time in [
        TimeIntegration::BackwardEuler { max_step_s: 19.0 },
        TimeIntegration::Sdirk2 { max_step_s: 19.0 },
    ] {
        f.model.multilayer_time = Some(time);
        let layers = f.advance(120.0).multilayer.unwrap();
        assert_eq!(layers.substeps, 8);
        assert_eq!(layers.limited_substeps, 0);
        assert_eq!(layers.gas_to_wall_j, 0.0);
        assert_eq!(before, serde_json::to_value(&f.state).unwrap());
    }
    assert!(
        serde_json::from_value::<DynamicThermalInput>(json!({
            "multilayer_time": {"scheme":"sdirk2","max_step_s":1.0}
        }))
        .is_err()
    );
    for max_step_s in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-30] {
        f.model.multilayer_time = Some(TimeIntegration::Sdirk2 { max_step_s });
        let result = f
            .state
            .advance_thermal_dynamic(&f.flows, &f.inlets, 60.0, &f.phase, &f.model);
        assert!(result.unwrap_err().contains("multilayer"));
        assert_eq!(before, serde_json::to_value(&f.state).unwrap());
    }
}

#[test]
fn moving_hydrogen_and_reversal_replay_without_changing_transport_grid() {
    let mut f = Fixture::new(&VariableCp, GAS, SOLID, RATE, 1.0);
    f.model.multilayer_time = Some(TimeIntegration::Sdirk2 { max_step_s: 0.7 });
    f.phase.injection_temperature_k = [("a".into(), temp(318.0)), ("b".into(), temp(278.0))].into();
    let hydrogen = Composition::methane_hydrogen(0.5).unwrap();
    f.flows.element_ports_kg_s.insert("p".into(), [0.1; 2]);
    f.flows.external_kg_s = [("a".into(), 0.1), ("b".into(), -0.1)].into();
    f.inlets
        .insert("a".into(), Composition::pure(Component::Methane));
    let first = f.advance(7.0);
    let saved = serde_json::to_vec(&f.state).unwrap();
    f.flows.element_ports_kg_s.insert("p".into(), [-0.1; 2]);
    f.flows.external_kg_s = [("a".into(), -0.1), ("b".into(), 0.1)].into();
    f.inlets = [("b".into(), hydrogen)].into();
    let direct = f.advance(8.0);
    assert_eq!(
        first.multilayer.unwrap().final_j,
        direct.multilayer.as_ref().unwrap().initial_j
    );
    let state = serde_json::to_vec(&f.state).unwrap();
    f.state = serde_json::from_slice(&saved).unwrap();
    let replay = f.advance(8.0);
    assert_eq!(state, serde_json::to_vec(&f.state).unwrap());
    assert_eq!(
        serde_json::to_vec(&direct).unwrap(),
        serde_json::to_vec(&replay).unwrap()
    );
    assert_eq!(
        f.state.columns()["p"].parcels().last().unwrap().composition,
        hydrogen
    );
}
