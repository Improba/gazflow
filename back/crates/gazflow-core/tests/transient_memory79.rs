//! Compact versus full comparisons on binary trees with signed demands.
use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::Network,
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition,
        adaptation::{RefinementStudy, Stop},
        posterior::{PosteriorPolicy, PosteriorReport, Problem, Status},
    },
    units::Temperature,
};
use serde_json::json;

const POLICY: PosteriorPolicy = PosteriorPolicy {
    pressure_pa: 5.,
    flow_kg_s: 0.001,
    linepack_kg: 0.001,
    max_cells: 1024,
    max_steps_per_run: 256,
};

fn tree<T>(
    leaves: usize,
    duration_s: f64,
    event: bool,
    test: impl FnOnce(RefinementStudy<'_>) -> T,
) -> T {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for i in 1..2 * leaves {
        let kind = if i == 1 {
            "entry"
        } else if i >= leaves {
            "exit"
        } else {
            "interior"
        };
        nodes.push(json!({"id":i.to_string(),"kind":kind,"elevation_m":0.}));
        if i > 1 {
            let from = if event && i == leaves {
                "i".to_owned()
            } else {
                (i / 2).to_string()
            };
            edges.push(
                json!({"id":format!("p{i}"),"kind":"pipe","from":from,"to":i.to_string(),
                   "length_m":1000.,"diameter_m":0.8,"roughness_m":0.}),
            );
        }
    }
    if event {
        nodes.push(json!({"id":"i","kind":"interior","elevation_m":0.}));
        edges.push(json!({"id":"gate","kind":"valve","from":(leaves/2).to_string(),"to":"i"}));
    }
    let network: Network = serde_json::from_value(json!({"nodes":nodes,"edges":edges})).unwrap();
    let mut schedule = BoundarySchedule::new(
        [0., -1., 1., -0.5, 0.]
            .into_iter()
            .enumerate()
            .map(|(i, q)| {
                let mut flows = json!({});
                for n in leaves..2 * leaves {
                    flows[n.to_string()] = json!(q * if n % 2 == 0 { 1. } else { -0.5 });
                }
                BoundaryKnot {
                    time_s: (i as f64) * duration_s / 4.,
                    transition: Transition::Linear,
                    conditions: serde_json::from_value(json!({
                        "pressure_pa_abs":{"1":3e6},
                        "mass_injection_kg_s":flows
                    }))
                    .unwrap(),
                }
            })
            .collect(),
    )
    .unwrap();
    if event {
        schedule =
            schedule
                .with_conditional_events(vec![serde_json::from_value(json!({
            "id":"isolate","quantity":{"kind":"node_pressure","node_id":leaves.to_string()},
            "direction":"below","threshold":2999800.,"time_tolerance_s":0.01,
            "delay_s":20.,"action":{"kind":"close","element_id":"gate"}
        })).unwrap()])
                .unwrap();
    }
    let gas = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(320.).unwrap());
    hydraulic.max_cell_length_m = Some(125.);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let config = TransientConfig::new(hydraulic);
    test(RefinementStudy {
        network: &network,
        schedule: &schedule,
        config: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        solver: SolverOptions {
            integrator: Integrator::ImplicitEuler,
            step_control: StepControl {
                adaptive: false,
                max_seconds: 1.,
                ..Default::default()
            },
            ..Default::default()
        },
        duration_s,
    })
}

// Only the sample history may differ. Compare the entire remaining report,
// including floor diagnostics, run stops, model stamps, marks and counters.
fn normalize(r: &mut PosteriorReport, compact: bool) {
    for run in [
        Some(&mut r.candidate),
        r.space.pilot.as_mut().ok(),
        r.space.control.as_mut().ok(),
        r.time.pilot.as_mut().ok(),
        r.time.control.as_mut().ok(),
    ]
    .into_iter()
    .flatten()
    {
        let series = &mut run.series;
        assert_eq!(
            series.samples.len(),
            if compact { 1 } else { series.accepted_steps }
        );
        let last = series.samples.pop().unwrap();
        series.samples = vec![last];
    }
}

fn parity(study: &RefinementStudy<'_>, policy: PosteriorPolicy) -> Result<PosteriorReport, Stop> {
    let mut full = study.posterior(policy);
    let mut compact = study.posterior_compact(policy, 100_000);
    if let Ok(r) = &mut full {
        normalize(r, false);
    }
    if let Ok(r) = &mut compact {
        normalize(r, true);
    }
    assert_eq!(
        serde_json::to_string(&full).unwrap(),
        serde_json::to_string(&compact).unwrap()
    );
    compact
}

#[test]
fn budget_covers_every_accepted_step_including_unpublished_ones() {
    tree(2, 8., false, |study| {
        let width = 2 + 3 + 2 + 2;
        let budget = POLICY.max_steps_per_run * width;
        for max in [0, budget - 1] {
            assert!(matches!(
                study.posterior_compact(POLICY, max),
                Err(Stop::Invalid { .. })
            ));
        }
        let huge = PosteriorPolicy {
            max_steps_per_run: usize::MAX,
            ..POLICY
        };
        assert!(matches!(
            study.posterior_compact(huge, usize::MAX),
            Err(Stop::Invalid { .. })
        ));
        let r = study.posterior_compact(POLICY, budget).unwrap();
        assert_eq!(r.space.indicators.unwrap().common_steps, 16);
        assert_eq!(r.time.indicators.unwrap().common_steps, 8);
        let mut config = study.config.clone();
        config.output_times_s = Some(vec![2., 4., 6., 8.]);
        config.retain_outputs_only = true;
        let study = RefinementStudy {
            config: &config,
            ..study
        };
        let report = parity(&study, POLICY).unwrap();
        assert!(!report.space.indicators.unwrap().marked_pipes.is_empty());
        assert!(!report.time.indicators.unwrap().marked_windows.is_empty());
    });
}

#[test]
fn no_interpolation_or_suppression_of_failures() {
    tree(2, 8., false, |mut study| {
        let policy = PosteriorPolicy {
            max_cells: 32,
            max_steps_per_run: 16,
            ..POLICY
        };
        let r = parity(&study, policy).unwrap();
        assert!(matches!(r.space.control, Err(Stop::CellBudget)));
        assert!(matches!(r.time.control, Err(Stop::StepBudget { .. })));
        assert_eq!(r.status, Status::Unresolved);
        assert!(matches!(
            parity(
                &study,
                PosteriorPolicy {
                    max_steps_per_run: 1,
                    ..POLICY
                }
            ),
            Err(Stop::StepBudget { .. })
        ));
        study.solver.step_control.max_seconds = 4.;
        let r = parity(&study, POLICY).unwrap();
        assert!(matches!(
            r.time.indicators,
            Err(Problem::IncomparableSteps { .. })
        ));
        study.solver.step_control.max_seconds = 0.25;
        let r = parity(&study, POLICY).unwrap();
        assert!(matches!(r.space.pilot, Err(Stop::TimeFloor { .. })));
    });
}

#[test]
fn unresolved_event_keeps_records_and_prevents_approval() {
    tree(2, 8., true, |study| {
        let r = parity(&study, POLICY).unwrap();
        assert!(!r.candidate.series.events.is_empty());
        assert_eq!(r.space.indicators.unwrap_err(), Problem::UnresolvedEvent);
        assert_eq!(r.time.indicators.unwrap_err(), Problem::UnresolvedEvent);
    });
}

#[test]
#[ignore = "run in separate Linux processes under the validation profile"]
fn peak_memory() {
    use sha2::{Digest, Sha256};
    let leaves = std::env::var("LEAVES")
        .unwrap_or_else(|_| "8".into())
        .parse()
        .unwrap();
    let compact = match std::env::var("HISTORY")
        .unwrap_or_else(|_| "compact".into())
        .as_str()
    {
        "full" => false,
        "compact" => true,
        _ => panic!("expected full or compact"),
    };
    tree(leaves, 64., false, |study| {
        let mut report = if compact {
            study.posterior_compact(POLICY, POLICY.max_steps_per_run * 93)
        } else {
            study.posterior(POLICY)
        }
        .unwrap();
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let peak = status
            .lines()
            .find(|line| line.starts_with("VmHWM:"))
            .unwrap();
        assert_eq!(report.space.indicators.as_ref().unwrap().common_steps, 128);
        assert_eq!(report.time.indicators.as_ref().unwrap().common_steps, 64);
        assert_eq!(
            report.time.control.as_ref().unwrap().series.accepted_steps,
            256
        );
        normalize(&mut report, compact);
        let digest = Sha256::digest(serde_json::to_vec(&report).unwrap());
        println!("leaves={leaves} compact={compact} {peak} normalized_sha256={digest:x}");
    });
}
