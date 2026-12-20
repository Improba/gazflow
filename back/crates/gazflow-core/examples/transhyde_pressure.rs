//! Replay an equivalent, horizontal, rough pipe. No pressure target in the input.
use gazflow_core::{
    elements::pipe::{IsothermalGas, PipeCell, PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::Gerg2008,
    },
    units::Temperature,
};
use serde::Deserialize;
use std::{
    error::Error,
    io::{self, BufRead},
};

#[derive(Deserialize)]
struct Input {
    id: String,
    p: f64,
    q: f64,
    x: f64,
    fa: f64,
    fb: f64,
}

fn predict(input: &Input) -> Result<(Option<f64>, Option<f64>), Box<dyn Error>> {
    let composition = Composition::pure(Component::Hydrogen);
    let gas = IsothermalGas::new(&Gerg2008, &composition, Temperature::from_kelvin(283.15)?);
    let mut pipe = PipeCell {
        length_m: 1e5,
        diameter_m: 1.,
        roughness_m: 0.,
        elevation_change_m: 0.,
        efficiency: 1.,
        friction: PipeFriction::Constant(0.01),
    };
    // A common conversion factor cancels since the friction coefficient is constant.
    let fa = input.fa / 100.;
    let fb = input.fb / 100.;
    let dp2 = (input.p - input.q) * (input.p + input.q);
    let loss = dp2 - pipe.residual(&[input.p, input.q, fa], &gas)?;
    pipe.length_m *= dp2 / loss;
    if !(pipe.length_m > 0. && pipe.length_m.is_finite()) {
        return Err("invalid length".into());
    }
    let solve = |left: f64, flow: f64| -> Result<Option<f64>, Box<dyn Error>> {
        let residual = |right| pipe.residual(&[left, right, flow], &gas);
        let (mut lo, mut hi) = (1e5, 15e6);
        if residual(lo)? < 0. || residual(hi)? > 0. {
            return Ok(None);
        }
        for _ in 0..44 {
            let mid = (lo + hi) / 2.;
            if residual(mid)? > 0. {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(Some((lo + hi) / 2.))
    };
    Ok((solve(input.p, fa)?, solve(input.x, fb)?))
}
fn main() -> Result<(), Box<dyn Error>> {
    for line in io::stdin().lock().lines() {
        let input: Input = serde_json::from_str(&line?)?;
        let (replay, pred) = predict(&input)?;
        println!(
            "{}",
            serde_json::json!({"id":input.id,"pred":pred,"replay":replay})
        );
    }
    Ok(())
}
#[test]
fn reverse_and_no_flow() {
    let mut a = Input {
        id: String::new(),
        p: 5e6,
        q: 4e6,
        x: 4e6,
        fa: 700.,
        fb: -700.,
    };
    let (q, r) = predict(&a).unwrap();
    assert!((q.unwrap() - 4e6).abs() < 0.01);
    assert!((r.unwrap() - 5e6).abs() < 0.01);
    a.fb = 0.;
    assert!((predict(&a).unwrap().1.unwrap() - 4e6).abs() < 0.01);
    a.fb = 1e6;
    assert!(predict(&a).unwrap().1.is_none());
}
