//! R03 et R05 : une butée de débit peut survenir après la fin de la pointe.
//! Protocole dans docs/science/validation/transient/manoeuvres40/criteres.md.
use gazflow_core::{
    elements::{
        active::ActiveMode,
        pipe::PipeFriction,
        regulator::{FlowLimit, PressureBranch, RegulatorMode},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions},
    reservoir::{CapacityPoint, Constraint, Phase, Reservoir},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    transient::{PipePointState, TransientConfig, TransientState, TransientStepper},
    units::Temperature,
};
use serde_json::json;

const START: f64 = 11_250.;
const MIN: f64 = 11_238.;
const SETPOINT: f64 = 4_500_000.;
const HZ: usize = 65_536;
const CAP_TIME: f64 = 5.150728;
const RELEASE_TIME: f64 = 13.74992;

fn close(value: f64, expected: f64, tolerance: f64) {
    assert!(
        (value - expected).abs() <= tolerance,
        "{value} au lieu de {expected} à {tolerance} près"
    );
}

// Caractéristiques exactes de la conduite linéaire et intégration trapézoïdale
// de la cuve seule. Le retour depuis le régulateur demande deux traversées.
fn reference() -> Vec<f64> {
    let h = 1. / HZ as f64;
    let mut b = vec![0_f64; 16 * HZ + 1];
    let mut masses = vec![START];
    let mut x = 0.;
    let mut a = 0.;
    let mut changes = Vec::new();
    for i in 1..b.len() {
        let old = a;
        if i >= 8 * HZ {
            let incident = b[i - 8 * HZ];
            a = incident.min(2. - incident);
        }
        let demand = if i <= 5 * HZ { 4. } else { 0. };
        x = (x * (1. - h / 8.) + h * (old + a - demand)) / (1. + h / 8.);
        b[i] = a - x / 4.;
        if i <= 12 * HZ && (b[i] >= 1.) != (b[i - 1] >= 1.) {
            changes.push(i as f64 * h + 4.);
        }
        if i <= 8 * HZ {
            let t = i as f64 * h;
            close(
                x,
                -16. * (1. - (-t.min(5.) / 4.).exp()) * (-(t - 5.).max(0.) / 4.).exp(),
                1e-8,
            );
        }
        masses.push(START + x);
    }
    assert_eq!(changes.len(), 2);
    close(changes[0], CAP_TIME, 1e-4);
    close(changes[1], RELEASE_TIME, 1e-4);
    close(masses[16 * HZ], 11_249.318_1, 1e-4);
    masses
}

#[derive(Clone)]
struct State {
    pipe: TransientState,
    tank: f64,
    linepack: f64,
    supply: f64,
    delivered: f64,
    capped: bool,
    changes: Vec<f64>,
    max_balance: f64,
}

fn initial(cells: usize) -> State {
    let profile = vec![
        PipePointState {
            pressure_pa_abs: SETPOINT,
            density_kg_m3: SETPOINT / 160_000.,
            mass_flow_kg_s: 3.,
        };
        cells + 1
    ];
    let pipe = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":6_000_000.0,"amont":SETPOINT,"cuve":SETPOINT},
        "pipes":{"p":profile},"element_inlet_flow_kg_s":{"r":3.0,"p":3.0}
    }))
    .unwrap();
    State {
        pipe,
        tank: START,
        linepack: START,
        supply: 0.,
        delivered: 0.,
        capped: false,
        changes: vec![],
        max_balance: 0.,
    }
}

struct Bench<'a, 'b> {
    stepper: TransientStepper<'a, 'b>,
    reservoir: Reservoir,
    conditions: SimulationConditions,
    network_id: Fingerprint,
    dt: f64,
}

impl Bench<'_, '_> {
    // Un essai ne modifie jamais l'historique accepté. La pression de la cuve
    // ferme le réseau et le débit mesuré en retour doit fermer le bilan B07.
    fn advance(&mut self, state: &mut State, t: f64, draw: f64) -> Result<(), f64> {
        let dt = self.dt;
        let mut transfer = state.pipe.pipes["p"].last().unwrap().mass_flow_kg_s;
        for _ in 0..10 {
            let request = Phase {
                duration_s: dt,
                injection_kg_s: transfer,
                withdrawal_kg_s: draw,
            };
            let run = self.reservoir.simulate(state.tank, &[request], dt).unwrap();
            let phase = &run.phases[0];
            self.conditions
                .pressure_pa_abs
                .insert("cuve".into(), phase.state.pressure_pa_abs);
            let stamp = ModelStamp::new(
                ModelOptions {
                    eos: EosModel::IdealGas,
                    convective_term: false,
                    // Analytic isothermal reference: the storage law is pinned.
                    pipe_storage: PipeStorage::Isothermal,
                    ..Default::default()
                },
                SolverOptions {
                    integrator: Integrator::ImplicitEuler,
                    relative_tolerance: 1e-13,
                    ..Default::default()
                },
                self.network_id.clone(),
                Fingerprint::from_bytes(
                    &serde_json::to_vec(&(&self.conditions, request, t)).unwrap(),
                ),
                EosEvaluation::Direct,
            )
            .unwrap();
            let solution = self
                .stepper
                .euler(&self.conditions, &state.pipe, dt, stamp)
                .unwrap_or_else(|e| panic!("t={t}, pas {dt} : {e:?}"));
            let step = solution.values();
            let pipe = &step.state;
            let outlet = -step.hydraulics.net_injection_kg_s["cuve"];
            assert!((0.0..10.).contains(&outlet));
            if (outlet - transfer).abs() > 1e-9 {
                transfer = outlet;
                continue;
            }
            close(outlet, phase.injected_kg / dt, 1e-9);
            close(outlet, pipe.pipes["p"].last().unwrap().mass_flow_kg_s, 1e-9);
            close(
                pipe.pressure_pa_abs["cuve"],
                phase.state.pressure_pa_abs.pascals(),
                0.001,
            );
            close(phase.unaccepted_injection_kg, 0., 1e-9);
            if let Some(event) = run.first_constraint {
                assert_eq!(event.constraints, [Constraint::MinimumInventory]);
                assert!(state.tank > MIN && phase.state.inventory_kg == MIN);
                assert!(phase.unserved_withdrawal_kg > 1e-9 && (0.0..dt).contains(&event.time_s));
                return Err(t - dt + event.time_s);
            }
            close(phase.unserved_withdrawal_kg, 0., 1e-9);
            close(phase.withdrawn_kg, draw * dt, 1e-9);
            let supply = step.hydraulics.net_injection_kg_s["source"];
            let pressure = pipe.pressure_pa_abs["amont"];
            close(supply, pipe.element_inlet_flow_kg_s["r"], 1e-9);
            assert!(supply > 0. && supply <= 5. + 1e-8 && pressure <= SETPOINT + 0.001);
            let capped = match pipe.modes.as_ref().unwrap().elements["r"] {
                ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::Regulating)) => {
                    close(pressure, SETPOINT, 0.001);
                    false
                }
                ActiveMode::Regulator(RegulatorMode::FlowAtLimit(FlowLimit::Maximum)) => {
                    close(supply, 5., 1e-8);
                    true
                }
                mode => panic!("mode inattendu à {t} s : {mode:?}"),
            };
            assert_eq!(step.active_mode_changed, capped != state.capped);
            if capped != state.capped {
                state.changes.push(t);
            }
            close(step.linepack_balance_error_kg, 0., 1e-8);
            close(pipe.cumulative_balance_error_kg, 0., 1e-7);
            let total = phase.state.inventory_kg + step.linepack_kg;
            close(
                total - state.tank - state.linepack,
                dt * (supply - draw),
                1e-6,
            );
            state.supply += dt * supply;
            state.delivered += phase.withdrawn_kg;
            let balance = total - 2. * START - state.supply + state.delivered;
            close(balance, 0., 1e-6);
            state.max_balance = state.max_balance.max(balance.abs());
            state.tank = phase.state.inventory_kg;
            state.linepack = step.linepack_kg;
            state.pipe = pipe.clone();
            state.capped = capped;
            return Ok(());
        }
        panic!("échec du raccordement à {t} s");
    }
}

fn run(cells: usize, reference: &[f64], time_tol: f64, mass_tol: f64) -> f64 {
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"source","kind":"entry","elevation_m":0.0},
                 {"id":"amont","kind":"interior","elevation_m":0.0},
                 {"id":"cuve","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"regulator","id":"r","from":"source","to":"amont"},
                 {"kind":"pipe","id":"p","from":"amont","to":"cuve","length_m":1600.,
                   "diameter_m":(1./std::f64::consts::PI).sqrt(),"roughness_m":0.0}]
    }))
    .unwrap();
    let conditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":6_000_000.0},
        "regulation":{"r":{"command":"in_service",
                           "pressure_setpoint_pa_abs":SETPOINT,"max_flow_kg_s":5.0}}
    }))
    .unwrap();
    let temperature = Temperature::from_kelvin(320.).unwrap();
    let capacity = [MIN, 12_000.].map(|inventory_kg| CapacityPoint {
        inventory_kg,
        max_injection_kg_s: 10.,
        max_withdrawal_kg_s: 10.,
    });
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &gas, temperature);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(1600. / cells as f64);
    let config = TransientConfig::new(hydraulic);
    let hz = cells / 4;
    let dt = 1. / hz as f64;
    let mut bench = Bench {
        stepper: TransientStepper::new(&network, &config),
        reservoir: Reservoir::ideal(400., temperature, 500., capacity.into()).unwrap(),
        network_id: Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        conditions,
        dt,
    };
    let mut state = initial(cells);
    let mut max_error = 0_f64;
    let mut refusal = None;
    for i in 1..=16 * hz {
        let t = i as f64 * dt;
        let draw = if i <= 5 * hz { 7. } else { 3. };
        bench.advance(&mut state, t, draw).unwrap();
        assert_eq!(state.pipe.pipes["p"].len(), cells + 1);
        let error = (state.tank - reference[i * HZ / hz]).abs();
        assert!(error.is_finite());
        max_error = max_error.max(error);
        if i == 5 * hz {
            let mut late = state.clone();
            for j in i + 1..=6 * hz {
                let end = j as f64 * dt;
                if let Err(contact) = bench.advance(&mut late, end, 7.) {
                    assert!(end - dt < contact && contact < end);
                    assert_eq!(late.changes.len(), 1);
                    close(late.delivered, (end - dt) * 7., 1e-9);
                    close(late.changes[0], CAP_TIME, time_tol);
                    close(end, 4. * 4_f64.ln(), 2. * dt);
                    refusal = Some((end - dt, end, contact, late.changes[0]));
                    break;
                }
            }
            bench.stepper.reset_factors();
        }
    }
    println!(
        "{cells} mailles, refus {:?}, bascules {:?}, stock final {:.7} kg, écart maximal {:.7} kg, bilan {:.3e} kg",
        refusal.unwrap(),
        state.changes,
        state.tank,
        max_error,
        state.max_balance
    );
    close(state.delivered, 68., 1e-9);
    assert_eq!(state.changes.len(), 2);
    close(state.changes[0], CAP_TIME, time_tol);
    close(state.changes[1], RELEASE_TIME, time_tol);
    close(max_error, 0., mass_tol);
    max_error
}

#[test]
fn autonomie_et_reprise_apres_reflexion() {
    run(64, &reference(), 0.25, 1.2);
}

#[test]
#[ignore = "R03 et R05 sur trois grilles, profil validation avec --include-ignored"]
fn raffinement_apres_reflexion() {
    let reference = reference();
    let mut previous = f64::INFINITY;
    for (cells, time_tol, mass_tol) in [(64, 0.25, 1.2), (128, 0.15, 0.8), (256, 0.10, 0.5)] {
        let error = run(cells, &reference, time_tol, mass_tol);
        assert!(error < previous);
        previous = error;
    }
}
