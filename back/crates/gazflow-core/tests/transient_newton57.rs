//! S3. On a short pipe with both rates imposed, mass is known analytically.
//! Neither local estimator measures pressure or the relaxing offset directly.

use gazflow_core::{
    elements::pipe::{IsothermalGas, PipeCell, PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::{Eos, Gerg2008},
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Network, SimulationConditions},
    options::{ErrorEstimator, FrictionLaw, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    transient::{
        BoundaryKnot, BoundarySchedule, NewtonPolicy, TransientConfig, TransientSeries, Transition,
        initial_state, simulate,
    },
    units::{Pressure, Temperature},
};
use serde_json::json;

const TIMES: [f64; 6] = [8., 16., 24., 32., 40., 48.];

fn schedule() -> BoundarySchedule {
    let knot = |time_s, inlet, transition| BoundaryKnot {
        time_s,
        transition,
        conditions: serde_json::from_value(json!({
            "mass_injection_kg_s": {"a": inlet, "b": -10.0}
        }))
        .unwrap(),
    };
    use Transition::{Hold, Linear};
    BoundarySchedule::new(vec![
        knot(0., 10., Hold),
        knot(8., 10.05, Linear),
        knot(16., 10.1, Linear),
        knot(24., 10.05, Linear),
        knot(32., 10., Linear),
        knot(40., 9.95, Hold),
        knot(48., 9.95, Hold),
    ])
    .unwrap()
}

fn mass_change(t: f64) -> f64 {
    if t <= 16. {
        0.05 * t * t / 16.
    } else if t <= 32. {
        1.6 - 0.05 * (32. - t).powi(2) / 16.
    } else {
        1.6 - 0.05 * (t - 40.).max(0.)
    }
}

fn check(series: &TransientSeries, initial_mass: f64) -> [[f64; 2]; 6] {
    assert_eq!(series.samples.last().unwrap().time_s, 48.);
    assert!(series.restart_euler_steps >= 1);
    let restart = series.samples.iter().find(|s| s.time_s > 40.).unwrap();
    assert_eq!(restart.integrator, Integrator::ImplicitEuler);
    for sample in &series.samples {
        let expected = mass_change(sample.time_s);
        let state = &sample.values.state;
        assert!((sample.values.linepack_kg - initial_mass - expected).abs() < 1e-7);
        assert!((state.cumulative_boundary_mass_kg - expected).abs() < 1e-7);
        assert!(state.cumulative_balance_error_kg.abs() < 1e-7);
    }
    TIMES.map(|time| {
        let sample = series.samples.iter().find(|s| s.time_s == time).unwrap();
        let state = &sample.values.state;
        [
            state.pressure_pa_abs["b"],
            state.pipe_cell_temperature_offset_k["p"][0][1],
        ]
    })
}

fn gap(a: &[[f64; 2]; 6], b: &[[f64; 2]; 6]) -> [f64; 2] {
    [0, 1].map(|i| {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x[i] - y[i]).abs())
            .fold(0., f64::max)
    })
}

#[test]
fn density_estimates_are_not_pressure_error_bounds() {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a", "kind":"entry", "elevation_m":0.0},
            {"id":"b", "kind":"exit", "elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe", "id":"p", "from":"a", "to":"b", "length_m":20.0,
             "diameter_m":0.5, "roughness_m":0.0001}
        ]
    }))
    .unwrap();
    let start: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":6e6}, "mass_injection_kg_s":{"b":-10.0}
    }))
    .unwrap();
    let schedule = schedule();
    let t = Temperature::from_kelvin(288.15).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(t),
            sources: vec![mixture],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let mut hydraulic = SteadyConfig::new(&Gerg2008, &mixture, t);
    hydraulic.table = Some((&table, &[1.]));
    let mut config = TransientConfig::new(hydraulic);
    assert_eq!(config.newton_policy, NewtonPolicy::Auto);
    config.measure_exit_masses = true;
    config.quasi_steady_below_m = Some(20.);
    let stamp = |input: &[u8], solver| {
        ModelStamp::new(
            ModelOptions::default(),
            solver,
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(input),
            table.evaluation(),
        )
        .unwrap()
    };
    let stationary = steady::solve(
        &network,
        &start,
        &config.hydraulic,
        None,
        stamp(
            &serde_json::to_vec(&start).unwrap(),
            SolverOptions::default(),
        ),
    )
    .unwrap();
    let initial = initial_state(&network, &config, &stationary).unwrap();
    assert_eq!(initial.pipes["p"].len(), 2);
    let before = initial.linepack_kg(&network).unwrap();

    // Scale the exchange time relative to the direct EOS at the inlet.
    // The evolving stage response still recomputes all transport properties.
    let cell = PipeCell {
        length_m: 20.,
        diameter_m: 0.5,
        roughness_m: 1e-4,
        efficiency: 1.,
        elevation_change_m: 0.,
        friction: PipeFriction::Dynamic(FrictionLaw::ColebrookWhite),
    };
    let inlet = Gerg2008
        .evaluate(Pressure::from_pascals(6e6).unwrap(), t, &mixture)
        .unwrap();
    let rate = IsothermalGas::new(&Gerg2008, &mixture, t)
        .exchange_rates(&cell, &inlet, 0., 10.)
        .unwrap()
        .inverse_time();
    use ErrorEstimator::{Embedded, StepDoubling};
    for tau in [40., 0.4] {
        config.exchange_time_factor = tau * rate;
        let input = serde_json::to_vec(&(&schedule, config.exchange_time_factor)).unwrap();
        let run = |adaptive, error_estimator, max_seconds| {
            let solver = SolverOptions {
                integrator: Integrator::TrBdf2,
                step_control: StepControl {
                    adaptive,
                    error_estimator,
                    max_seconds,
                    min_seconds: 0.001,
                    ..Default::default()
                },
                ..Default::default()
            };
            let series = simulate(
                &network,
                &schedule,
                &config,
                &initial,
                48.,
                stamp(&input, solver),
            )
            .unwrap();
            // Both estimators, including the Euler restart and the following
            // TR-BDF2 stages. Compare all accepted samples and diagnostics.
            if adaptive {
                for policy in [NewtonPolicy::Reference, NewtonPolicy::Predict] {
                    let mut predicted = config.clone();
                    predicted.newton_policy = policy;
                    let candidate = simulate(
                        &network,
                        &schedule,
                        &predicted,
                        &initial,
                        48.,
                        stamp(&input, solver),
                    )
                    .unwrap();
                    // Planning quadratures are intentionally absent from JSON.
                    for (left, right) in candidate.samples.iter().zip(&series.samples) {
                        let delivered = left.values.exit_mass_kg.as_ref().unwrap();
                        assert!(delivered.contains_key("b"));
                        assert_eq!(Some(delivered), right.values.exit_mass_kg.as_ref());
                    }
                    assert_eq!(
                        serde_json::to_vec(&candidate).unwrap(),
                        serde_json::to_vec(&series).unwrap(),
                        "Newton {policy:?} changed the series for {error_estimator:?}, h={max_seconds}, tau={tau}"
                    );
                }
            }
            let probes = check(&series, before);
            (series, probes)
        };
        let (_, fine) = run(false, StepDoubling, 1. / 16.);
        let (_, refined) = run(false, StepDoubling, 1. / 32.);
        let fine_gap = gap(&fine, &refined);
        eprintln!("S3 tau={tau} s, imposed 1/16 vs 1/32 s [Pa,K]={fine_gap:?}");
        for estimator in [StepDoubling, Embedded] {
            let (series, coarse) = run(true, estimator, 4.);
            let (_, middle) = run(true, estimator, 1.);
            let estimates: Vec<_> = series
                .samples
                .iter()
                .filter(|s| s.time_s <= 40.)
                .filter_map(|s| s.normalized_error)
                .collect();
            assert!(!estimates.is_empty());
            assert!(estimates.iter().all(|e| (0.0..1e-4).contains(e)));
            let local = estimates.into_iter().fold(0., f64::max);
            let wide = gap(&coarse, &refined);
            let narrow = gap(&middle, &refined);
            eprintln!(
                "S3 tau={tau} s, {estimator:?} accepted={} rejected={} stages={} local={local:e} vs 1/32 s [Pa,K] h=4 {wide:?}, h=1 {narrow:?}",
                series.accepted_steps, series.rejected_steps, series.implicit_stages
            );
            // Before the discontinuity, the norm sees the exactly integrable
            // density, even when the relaxed pressure is visibly off.
            assert!(
                coarse[..5]
                    .iter()
                    .zip(&refined)
                    .any(|(x, y)| (x[0] - y[0]).abs() > 1.)
            );
            for i in [0, 1] {
                assert!(fine_gap[i] < narrow[i] && narrow[i] < wide[i]);
            }
        }
    }
}
