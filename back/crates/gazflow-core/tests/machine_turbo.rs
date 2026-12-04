use gazflow_core::elements::station::thermo::Suction;
use gazflow_core::elements::station::turbo::{TurboError, TurboLimit, TurboMap};
use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::Gerg2008;
use gazflow_core::network::{Bounds, Compressor, CompressorKind, CompressorMeasurement};
use gazflow_core::real::{Dual, Real};
use gazflow_core::units::{Pressure, Temperature};

fn machine() -> Compressor {
    // Primary GasLib-11 station file, compressor T_CS2_M4. See the decimal
    // calculation and independent NIST suction state in docs/science/model/04-stations.md.
    Compressor {
        id: "T_CS2_M4".to_owned(),
        drive_id: "P_CS2_M4".to_owned(),
        speed_bounds_per_s: Bounds {
            min: Some(3500.0 / 60.0),
            max: Some(6500.0 / 60.0),
        },
        machine: CompressorKind::Turbo {
            head_coefficients: Some(Box::new([
                62.0918,
                -0.0292953,
                4.29877e-6,
                -58.9579,
                0.0265692,
                -2.57876e-6,
                4.32767,
                -0.00240606,
                2.45649e-7,
            ])),
            efficiency_coefficients: Some(Box::new([
                1.16239,
                -0.000178625,
                6.8119e-9,
                -0.063803,
                8.29481e-5,
                -6.36087e-9,
                -0.0327073,
                1.43794e-6,
                1.02304e-10,
            ])),
            surge_coefficients: Some([-49.8997, 27.7343, -0.0449561]),
            choke_coefficients: Some([-11.7751, 7.27912, 0.0567136]),
            choke_efficiency: None,
            characteristic: Vec::new(),
            surge_line: Vec::new(),
        },
    }
}

#[test]
fn gaslib_11_chart_closes_thermodynamics_with_speed_as_an_unknown() {
    let map = TurboMap::new(&machine()).unwrap();
    let speed = 5200.0 / 60.0;
    let point = map.evaluate(4.0, speed).unwrap();
    point.require_in_envelope().unwrap();
    assert!((point.head_j_kg - 39_220.170_56).abs() < 1e-8);
    assert!((point.efficiency - 0.840_431_167_36).abs() < 1e-12);
    assert!((point.margins.surge.value - 21_098.031_84).abs() < 1e-7);
    assert!((point.margins.choke.value - 20_971.372_96).abs() < 1e-7);

    let suction = Suction::evaluate(
        &Gerg2008,
        Pressure::from_pascals(2_500_000.0).unwrap(),
        Temperature::from_kelvin(300.0).unwrap(),
        &Composition::pure(Component::Methane),
    )
    .unwrap();
    let p2 = suction.outlet_pressure(point.head_j_kg).unwrap();
    let compression = suction
        .compression(p2, 67.094_526_188_435_06, point.efficiency)
        .unwrap();
    assert!((p2.pascals() - 3_226_574.514_298_237).abs() < 1e-5);
    assert!((compression.shaft_power_w - 3_131_081.833_886_368).abs() < 1e-5);
    assert!((compression.outlet_temperature_k.kelvin() - 322.662_023_298_217_44).abs() < 1e-8);

    let n = Dual::<1>::variable(speed, 0);
    let residual = map
        .head_residual(
            Dual::from_f64(compression.inlet_volume_flow_m3_s),
            n,
            Dual::from_f64(compression.adiabatic_head_j_kg),
        )
        .unwrap();
    assert!(residual.value().abs() < 1e-8);
    let centered = (map.head_residual(4.0, speed + 1e-3, 0.0).unwrap()
        - map.head_residual(4.0, speed - 1e-3, 0.0).unwrap())
        / 2e-3;
    assert!((residual.gradient()[0] - centered).abs() < 1e-5);
    assert!(residual.gradient()[0].abs() > 900.0);
    assert!(
        map.head_residual(4.0, speed - 1.0, point.head_j_kg)
            .unwrap()
            < 0.0
    );

    let mut trial_speed = 4800.0 / 60.0;
    for _ in 0..6 {
        let residual = map
            .head_residual(
                Dual::from_f64(compression.inlet_volume_flow_m3_s),
                Dual::<1>::variable(trial_speed, 0),
                Dual::from_f64(compression.adiabatic_head_j_kg),
            )
            .unwrap();
        trial_speed -= residual.value() / residual.gradient()[0];
    }
    assert!((trial_speed - speed).abs() < 1e-10);
}

#[test]
fn reports_each_signed_limit_at_intermediate_speeds() {
    let map = TurboMap::new(&machine()).unwrap();
    let n = 5250.0 / 60.0;
    for (q, n, limit) in [
        (2.9, n, TurboLimit::Surge),
        (6.2, n, TurboLimit::Choke),
        (4.0, 3400.0 / 60.0, TurboLimit::MinimumSpeed),
        (4.0, 6600.0 / 60.0, TurboLimit::MaximumSpeed),
    ] {
        let point = map.evaluate(q, n).unwrap();
        assert_eq!(
            point.require_in_envelope(),
            Err(TurboError::OutsideEnvelope(limit))
        );
    }

    // Independently calculated intersections at 5 200 rpm, from H(Q,n)=H_limit(Q).
    let n = 5200.0 / 60.0;
    let at_surge = map.evaluate(3.276_255_502_702_149, n).unwrap();
    let at_choke = map.evaluate(5.595_666_091_002_913, n).unwrap();
    assert!(at_surge.margins.surge.value.abs() < 1e-7);
    assert!(at_choke.margins.choke.value.abs() < 1e-7);
}

#[test]
fn sampled_lines_interpolate_at_a_speed_absent_from_the_catalogue() {
    let mut m = machine();
    let CompressorKind::Turbo {
        surge_coefficients,
        choke_coefficients,
        choke_efficiency,
        surge_line,
        characteristic,
        ..
    } = &mut m.machine
    else {
        unreachable!()
    };
    *surge_coefficients = None;
    *choke_coefficients = None;
    *choke_efficiency = Some(0.7);
    let measurement = |rpm, q, efficiency| CompressorMeasurement {
        speed_per_s: rpm / 60.0,
        inlet_flow_m3_s: q,
        adiabatic_head_j_kg: 30_000.0,
        efficiency,
    };
    *surge_line = vec![
        measurement(6000.0, 3.0, None),
        measurement(4000.0, 2.0, None),
    ];
    *characteristic = vec![
        measurement(4000.0, 4.0, Some(0.7)),
        measurement(6000.0, 6.0, Some(0.7)),
        measurement(5000.0, 4.0, Some(0.8)),
    ];
    let map = TurboMap::new(&m).unwrap();
    let point = map.evaluate(4.0, 5000.0 / 60.0).unwrap();
    assert!((point.margins.surge.value - 1.5).abs() < 1e-12);
    assert!((point.margins.choke.value - 1.0).abs() < 1e-12);
    point.require_in_envelope().unwrap();
    let differentiated = map
        .evaluate(Dual::from_f64(4.0), Dual::<1>::variable(5000.0 / 60.0, 0))
        .unwrap();
    assert!((differentiated.margins.surge.value.gradient()[0] + 0.03).abs() < 1e-14);
    assert!((differentiated.margins.choke.value.gradient()[0] - 0.06).abs() < 1e-14);
    assert_eq!(
        map.evaluate(5.1, 5000.0 / 60.0)
            .unwrap()
            .require_in_envelope(),
        Err(TurboError::OutsideEnvelope(TurboLimit::Choke)),
    );
    assert_eq!(
        map.evaluate(4.0, 6200.0 / 60.0).unwrap_err(),
        TurboError::SampledBoundaryDomain(TurboLimit::Surge)
    );
}
