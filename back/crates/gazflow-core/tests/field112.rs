//! Local pressure losses on Princeton Superpipe inputs. Scoring stays outside this test.

use std::f64::consts::PI;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use gazflow_core::elements::friction::{PipeFriction, darcy_mass_weight};
use gazflow_core::options::FrictionLaw;

const HEADER: &str = "id diameter_m mean_m_s density_kg_m3 viscosity_pa_s";

fn predictions(source: &str) -> String {
    let mut lines = source.lines();
    assert_eq!(lines.next(), Some(HEADER));
    let mut report = String::from("id speed_percent colebrook_pa_m hofer_pa_m\n");
    let mut previous = 0.0;
    let mut count = 0;
    for line in lines {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [id, d, u, rho, mu] = fields.as_slice() else {
            panic!("invalid Superpipe inputs: {line}");
        };
        let positive = |text: &str| {
            let value: f64 = text.parse().expect("invalid number");
            assert!(value.is_finite() && value > 0.0, "{line}");
            value
        };
        let [re, d, u, rho, mu] = [*id, *d, *u, *rho, *mu].map(positive);
        assert!(re > previous && (rho * u * d / mu / re - 1.0).abs() <= 0.0003);
        previous = re;
        count += 1;
        for percent in [99, 100, 101] {
            let speed = u * (f64::from(percent) / 100.0);
            let flow = rho * speed * PI * d * d / 4.0;
            let loss = |law| {
                let weight = darcy_mass_weight(flow, d, 0.0, mu, PipeFriction::Dynamic(law))
                    .expect("invalid friction law inputs");
                let gradient = weight / flow * rho * speed * speed / (2.0 * d);
                assert!(gradient.is_finite() && gradient > 0.0);
                gradient
            };
            let colebrook = loss(FrictionLaw::ColebrookWhite);
            let hofer = loss(FrictionLaw::Hofer);
            writeln!(report, "{id} {percent} {colebrook} {hofer}").unwrap();
        }
    }
    assert_eq!(count, 26);
    report
}

#[test]
#[ignore = "requires external Princeton profiles, see docs/science/validation/field112"]
fn superpipe_pressure_loss() {
    let dir = PathBuf::from(std::env::var_os("GAZFLOW_FIELD112_DIR").expect("input directory"));
    let source = fs::read_to_string(dir.join("inputs.txt")).unwrap();
    fs::write(dir.join("predictions.txt"), predictions(&source)).unwrap();
}
