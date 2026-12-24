//! R03/R05. Commande d'une vanne Cv par la pression d'une cuve.
//! Voir docs/science/validation/transient/regulation42/criteres.md.
use gazflow_core::{
    elements::{active::ActiveMode, cv_valve::CvMode, pipe::PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, RegulationControl, SimulationConditions},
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
fn diameter() -> f64 {
    (1. / std::f64::consts::PI).sqrt()
}

#[derive(Clone, Copy, Debug)]
struct Case {
    darcy: f64,
    travel_s: usize,
    peak: f64,
    decision_s: usize,
    due: f64,
}

const A: Case = Case {
    darcy: 0.02,
    travel_s: 2,
    peak: 7.,
    decision_s: 5,
    due: 68.,
};
const B: Case = Case {
    darcy: 0.03,
    travel_s: 4,
    peak: 7.5,
    decision_s: 4,
    due: 66.,
};

impl Case {
    fn pressure(self, i: usize, n: usize) -> f64 {
        let length = 1600. * (n - i) as f64 / n as f64;
        (4_500_000_f64.powi(2)
            + self.darcy * 160_000. * 9. * length / (diameter() * 0.25_f64.powi(2)))
        .sqrt()
    }
}

fn close(got: f64, expected: f64, tol: f64) {
    assert!(
        (got - expected).abs() <= tol,
        "{got} attendu {expected} à {tol} près"
    );
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    tank: f64,
    outlet: f64,
    head: f64,
}

#[derive(Debug)]
struct Run {
    samples: Vec<Sample>,
    events: Vec<f64>,
    contact: f64,
}

// Référence sans solveur de réseau, modèle B07 ni commande de la simulation.
// Transporter q ± pA/c depuis les deux points voisins avec la source de Darcy.
fn characteristics(case: Case, n: usize, sustained: bool) -> (Vec<Sample>, Vec<f64>, Option<f64>) {
    let hz = n / 4;
    let h = 1. / hz as f64;
    let mut pipe: Vec<_> = (0..=n).map(|i| (3_f64, case.pressure(i, n))).collect();
    let mut waves = vec![(0., 0.); n + 1];
    let mut mass = START;
    let mut opening = false;
    let mut travel = 0;
    let full = hz * case.travel_s;
    let mut events = Vec::new();
    let mut samples = Vec::new();

    for i in 1..=16 * hz {
        let t = i as f64 * h;
        if (!opening && mass <= 11_245.) || (opening && mass >= 11_247.) {
            opening = !opening;
            events.push(t - h);
        }
        if opening && travel < full {
            travel += 1;
            if travel == full {
                events.push(t);
            }
        } else if !opening && travel > 0 {
            travel -= 1;
            if travel == 0 {
                events.push(t);
            }
        }
        for (&(q, p), w) in pipe.iter().zip(&mut waves) {
            let flux = q - h * case.darcy * 160_000. * q * q.abs() / (2. * diameter() * 0.25 * p);
            *w = (flux + p / 1600., flux - p / 1600.);
        }
        let supply = 3. + 2. * travel as f64 / full as f64;
        pipe[0] = (supply, 1600. * (supply - waves[1].1));
        for j in 1..n {
            let (right, left) = (waves[j - 1].0, waves[j + 1].1);
            pipe[j] = ((right + left) / 2., (right - left) * 800.);
        }
        let draw = if sustained || i <= hz * case.decision_s {
            case.peak
        } else {
            3.
        };
        let incident = waves[n - 1].0;
        let next = (mass + h * (incident - draw)) / (1. + h / 4.);
        if next <= MIN {
            assert!(sustained && t <= 6.);
            return (
                samples,
                events,
                Some(t - h + h * (mass - MIN) / (mass - next)),
            );
        }
        pipe[n] = (incident - next / 4., 400. * next);
        samples.push(Sample {
            tank: next,
            outlet: pipe[n].0,
            head: pipe[0].1,
        });
        mass = next;
    }
    (samples, events, None)
}

fn reference(case: Case, n: usize) -> Run {
    let (samples, events, _) = characteristics(case, n, false);
    let contact = characteristics(case, n, true).2.unwrap();
    println!(
        "référence {n} cellules, événements {events:?}, contact {contact:.9} s, état final {:?}",
        samples.last().unwrap()
    );
    assert!(events.len() >= 4);
    Run {
        samples,
        events,
        contact,
    }
}

fn rated_cv() -> f64 {
    5. / ((27.3 / 3600.) * (2. / 3.) * (60_f64 * 37.5 * 0.20).sqrt())
}

#[derive(Clone, Debug)]
struct Control {
    target: f64,
    position: f64,
    events: Vec<f64>,
}

impl Control {
    fn command(&mut self, pressure: f64, t: f64, dt: f64, travel_s: usize) {
        let target = if pressure <= 4_498_000. {
            1.
        } else if pressure >= 4_498_800. {
            0.6
        } else {
            self.target
        };
        if target != self.target {
            self.events.push(t - dt);
            self.target = target;
        }
        let limit = 0.4 * dt / travel_s as f64;
        let delta = target - self.position;
        if delta != 0. {
            if delta.abs() <= limit + 1e-12 {
                self.position = target;
                self.events.push(t);
            } else {
                self.position += delta.signum() * limit;
            }
        }
        assert!((0.6..=1.).contains(&self.position));
    }
}

#[derive(Clone)]
struct State {
    pipe: TransientState,
    valve: Control,
    tank: f64,
    linepack: f64,
    initial_mass: f64,
    supplied: f64,
    served: f64,
    balance: f64,
}

fn initial(case: Case, n: usize, network: &Network) -> State {
    let profile: Vec<_> = (0..=n)
        .map(|i| {
            let p = case.pressure(i, n);
            PipePointState {
                pressure_pa_abs: p,
                density_kg_m3: p / 160_000.,
                mass_flow_kg_s: 3.,
            }
        })
        .collect();
    let pipe:TransientState = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":6_000_000.0,"amont":profile[0].pressure_pa_abs,"cuve":4_500_000.0},
        "pipes":{"p":profile},"element_inlet_flow_kg_s":{"v":3.0,"p":3.0}
    })).unwrap();
    let linepack = pipe.linepack_kg(network).unwrap();
    State {
        pipe,
        tank: START,
        linepack,
        initial_mass: linepack + START,
        supplied: 0.,
        served: 0.,
        balance: 0.,
        valve: Control {
            position: 0.6,
            target: 0.6,
            events: vec![],
        },
    }
}

struct Bench<'a, 'b> {
    stepper: TransientStepper<'a, 'b>,
    network_id: Fingerprint,
    conditions: SimulationConditions,
    reservoir: Reservoir,
    case: Case,
    dt: f64,
}

#[derive(Debug)]
struct Refusal {
    contact: f64,
    missing: f64,
}

impl Bench<'_, '_> {
    // Conserver l'état accepté pendant la résolution du raccordement.
    // Toutes les itérations d'un même pas voient exactement le même Cv.
    fn step(&mut self, state: &mut State, t: f64, draw: f64) -> Result<Sample, Refusal> {
        let dt = self.dt;
        let mut valve = state.valve.clone();
        valve.command(
            state.pipe.pressure_pa_abs["cuve"],
            t,
            dt,
            self.case.travel_s,
        );
        self.conditions.regulation.insert(
            "v".into(),
            RegulationControl::EffectiveCv {
                cv: rated_cv() * valve.position,
            },
        );
        let mut transfer = state.pipe.pipes["p"].last().unwrap().mass_flow_kg_s;
        for _ in 0..12 {
            // En sens inverse le retour vers la conduite s'ajoute au
            // soutirage externe. Seul ce dernier compte comme livré.
            let request = Phase {
                duration_s: dt,
                injection_kg_s: transfer.max(0.),
                withdrawal_kg_s: draw + (-transfer).max(0.),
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
                    &serde_json::to_vec(&(
                        &self.conditions,
                        request,
                        t,
                        self.case.darcy,
                        self.case.travel_s,
                    ))
                    .unwrap(),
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
            assert!(
                (draw - 10.0..10.).contains(&outlet),
                "débit cuve {outlet} à {t} s"
            );
            if (outlet - transfer).abs() > 1e-9 {
                transfer = outlet;
                continue;
            }
            let tank = phase.state.inventory_kg;
            let head = pipe.pressure_pa_abs["amont"];
            let supply = step.hydraulics.net_injection_kg_s["source"];
            assert_eq!(
                pipe.modes.as_ref().unwrap().elements["v"],
                ActiveMode::CvValve(CvMode::Choked)
            );
            assert!(head < 0.8 * 6_000_000.);
            close(supply, 5. * valve.position, 1e-8);
            close(supply, pipe.element_inlet_flow_kg_s["v"], 1e-8);
            close(supply, pipe.pipes["p"][0].mass_flow_kg_s, 1e-8);
            close(outlet, pipe.pipes["p"].last().unwrap().mass_flow_kg_s, 1e-8);
            let returned = dt * (-transfer).max(0.);
            close(outlet, (phase.injected_kg - returned) / dt, 1e-8);
            let delivered = phase.withdrawn_kg - returned;
            close(pipe.pressure_pa_abs["cuve"], 400. * tank, 0.001);
            close(phase.unaccepted_injection_kg, 0., 1e-9);
            close(step.linepack_balance_error_kg, 0., 1e-8);
            close(pipe.cumulative_balance_error_kg, 0., 1e-7);
            let total = tank + step.linepack_kg;
            close(
                total - state.linepack - state.tank,
                dt * supply - delivered,
                1e-6,
            );
            if let Some(event) = run.first_constraint {
                assert_eq!(event.constraints, [Constraint::MinimumInventory]);
                assert!(
                    returned == 0.
                        && state.tank > MIN
                        && tank == MIN
                        && phase.unserved_withdrawal_kg > 1e-9
                );
                close(
                    phase.unserved_withdrawal_kg,
                    dt * draw - phase.withdrawn_kg,
                    1e-9,
                );
                return Err(Refusal {
                    contact: t - dt + event.time_s,
                    missing: phase.unserved_withdrawal_kg,
                });
            }
            close(phase.unserved_withdrawal_kg, 0., 1e-9);
            close(delivered, draw * dt, 1e-9);
            state.supplied += dt * supply;
            state.served += delivered;
            let balance = total - state.initial_mass - state.supplied + state.served;
            close(balance, 0., 1e-6);
            state.balance = state.balance.max(balance.abs());
            state.pipe = pipe.clone();
            state.tank = tank;
            state.linepack = step.linepack_kg;
            state.valve = valve;
            return Ok(Sample { tank, outlet, head });
        }
        panic!("raccordement non résolu à {t} s");
    }
}

fn run(case: Case, n: usize) -> Run {
    let network:Network = serde_json::from_value(json!({
        "nodes":[{"id":"source","kind":"entry","elevation_m":0.0},
                 {"id":"amont","kind":"interior","elevation_m":0.0},
                 {"id":"cuve","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"cv_valve","id":"v","from":"source","to":"amont","cv":rated_cv(),
                   "sizing":{"diameter_mm":100.0,"forward":{"x_t":0.2,"x_tp":0.2,"piping_factor":1.0}}},
                 {"kind":"pipe","id":"p","from":"amont","to":"cuve","length_m":1600.,
                   "diameter_m":diameter(),"roughness_m":0.0}]
    })).unwrap();
    let temperature = Temperature::from_kelvin(320.).unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &gas, temperature);
    hydraulic.friction = Some(PipeFriction::Constant(case.darcy));
    hydraulic.max_cell_length_m = Some(1600. / n as f64);
    let config = TransientConfig::new(hydraulic);
    let hz = n / 4;
    let dt = 1. / hz as f64;
    let bench = || {
        let capacity = [MIN, 12_000.].map(|inventory_kg| CapacityPoint {
            inventory_kg,
            max_injection_kg_s: 10.,
            max_withdrawal_kg_s: 10.,
        });
        Bench {
            network_id: Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            stepper: TransientStepper::new(&network, &config),
            conditions: serde_json::from_value(json!({"pressure_pa_abs":{"source":6_000_000.0}}))
                .unwrap(),
            reservoir: Reservoir::ideal(400., temperature, 500., capacity.into()).unwrap(),
            case,
            dt,
        }
    };
    let mut state = initial(case, n, &network);
    // Vérifier qu'un pas sans pointe laisse le profil de Darcy stationnaire.
    let mut steady = state.clone();
    let check = bench().step(&mut steady, dt, 3.).unwrap();
    close(check.head, case.pressure(0, n), 0.001);
    close(check.outlet, 3., 1e-8);
    close(check.tank, START, 1e-8);
    let mut solver = bench();
    let decision = hz * case.decision_s;
    let mut samples = Vec::new();
    for i in 1..=decision {
        samples.push(solver.step(&mut state, i as f64 * dt, case.peak).unwrap());
    }
    assert_eq!(state.pipe.pipes["p"].len(), n + 1);
    let mut late = state.clone();
    let mut contact = None;
    for i in decision + 1..=6 * hz {
        let t = i as f64 * dt;
        let old_mass = late.tank;
        let old_position = late.valve.position;
        if let Err(r) = solver.step(&mut late, t, case.peak) {
            assert!(t - dt < r.contact && r.contact < t);
            close(late.served, (t - dt) * case.peak, 1e-9);
            assert_eq!(late.tank, old_mass);
            assert_eq!(late.valve.position, old_position);
            println!(
                "{n} refus [{:.7}, {t:.7}] s, contact {:.9} s, manque {:.9} kg, bilan {:.3e} kg",
                t - dt,
                r.contact,
                r.missing,
                late.balance
            );
            contact = Some(r.contact);
            break;
        }
    }
    // Redémarrage sans les caches du préfixe ni ceux de l'essai refusé.
    let mut restart = bench();
    for i in decision + 1..=16 * hz {
        samples.push(restart.step(&mut state, i as f64 * dt, 3.).unwrap());
    }
    let events = state.valve.events;
    let min_flow = samples.iter().map(|s| s.outlet).reduce(f64::min).unwrap();
    let min_tank = samples.iter().map(|s| s.tank).reduce(f64::min).unwrap();
    println!("{n} minimum cuve {min_tank:.9} kg, débit minimal {min_flow:.9} kg/s");
    println!(
        "{n} reprise, événements {events:?} s, livré {} kg, masse finale {:.9} kg, bilan {:.3e} kg",
        state.served, state.tank, state.balance
    );
    close(state.served, case.due, 1e-9);
    assert!(events.len() >= 4);
    close(events[1] - events[0], case.travel_s as f64, 1e-9);
    close(events[3] - events[2], case.travel_s as f64, 1e-9);
    assert!(events[0] < events[1] && events[1] < events[2] && events[2] < events[3]);
    if events.len() == 4 {
        assert_eq!(state.valve.position, 0.6);
    }
    Run {
        samples,
        events,
        contact: contact.unwrap(),
    }
}

fn compare(test: &Run, reference: &Run, limits: [f64; 4]) -> f64 {
    let stride = reference.samples.len() / test.samples.len();
    assert_eq!(stride * test.samples.len(), reference.samples.len());
    let mut errors = [0_f64; 4];
    for (i, s) in test.samples.iter().enumerate() {
        let r = reference.samples[(i + 1) * stride - 1];
        for (error, delta) in
            errors
                .iter_mut()
                .zip([s.tank - r.tank, s.outlet - r.outlet, s.head - r.head])
        {
            assert!(delta.is_finite());
            *error = error.max(delta.abs());
        }
    }
    assert_eq!(test.events.len(), reference.events.len());
    errors[3] = (test.contact - reference.contact).abs();
    for (t, r) in test.events.iter().zip(&reference.events) {
        errors[3] = errors[3].max((t - r).abs());
    }
    println!("écarts maximaux [kg, kg/s, Pa, s] {errors:?}");
    for (error, limit) in errors.into_iter().zip(limits) {
        close(error, 0., limit);
    }
    errors[0]
}

const COARSE: [f64; 4] = [1.20, 1., 2000., 0.60];

fn campaign(case: Case) {
    println!("{case:?}");
    let fine = reference(case, 2048);
    compare(&reference(case, 1024), &fine, [0.10, 0.04, 100., 0.03]);
    let grids = [
        (64, COARSE),
        (128, [0.8, 0.75, 1500., 0.40]),
        (256, [0.5, 0.55, 1100., 0.25]),
    ];
    let results = grids.map(|(n, _)| run(case, n));
    let mut previous = f64::INFINITY;
    for ((n, limits), result) in grids.into_iter().zip(&results) {
        print!("{n} cellules, ");
        let error = compare(result, &fine, limits);
        assert!(error < previous);
        previous = error;
    }
}

#[test]
fn course_et_reprise() {
    compare(&run(A, 64), &reference(A, 512), COARSE);
}

#[test]
#[ignore = "R03/R05, trois grilles et référence indépendante, profil validation"]
fn a_mise_au_point() {
    campaign(A);
}

#[test]
#[ignore = "R03/R05, essai réservé, profil validation"]
fn b_reserve() {
    campaign(B);
}
