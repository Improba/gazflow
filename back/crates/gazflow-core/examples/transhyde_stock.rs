//! Evaluate the two half-volumes of a single normalised cell with prescribed boundary states.
use gazflow_core::{
    elements::pipe::{PipeCell, PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::{Eos, Gerg2008, PseudoCritical, PseudoCriticalForm},
    },
    transient::pipe::PipeHistory,
    units::{Pressure, Temperature},
};
use serde::Deserialize;
use std::{
    error::Error,
    io::{self, BufRead},
};

#[derive(Deserialize)]
struct Input {
    id: String,
    p: [f64; 2],
    t: [f64; 2],
}

fn mass(eos: &dyn Eos, p: [f64; 2], t: [f64; 2]) -> Result<f64, Box<dyn Error>> {
    let gas = Composition::pure(Component::Hydrogen);
    let mut density = [0.; 2];
    for i in 0..2 {
        density[i] = eos
            .evaluate(
                Pressure::from_pascals(p[i])?,
                Temperature::from_kelvin(t[i])?,
                &gas,
            )?
            .values
            .density_kg_m3;
    }
    let history = PipeHistory {
        density_kg_m3: density,
        mass_flow_kg_s: [0.; 2],
    };
    // Only the volume matters in linepack_kg. It cancels in the ratio of two scenarios.
    let cell = PipeCell {
        length_m: 4. / std::f64::consts::PI,
        diameter_m: 1.,
        roughness_m: 0.,
        elevation_change_m: 0.,
        efficiency: 1.,
        friction: PipeFriction::Constant(0.01),
    };
    Ok(history.linepack_kg(&cell)?)
}

fn papay() -> Result<PseudoCritical, Box<dyn Error>> {
    Ok(PseudoCritical::new(
        Pressure::from_pascals(1_296_357.606_055_308_4)?,
        Temperature::from_kelvin(33.144_332_688_311_3)?,
        0.002_015_88,
        14_300.,
        PseudoCriticalForm::Papay,
    )?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let gas: &dyn Eos = match std::env::args().nth(1).as_deref() {
        Some("gerg") => &Gerg2008,
        Some("papay") => &papay()?,
        _ => return Err("expected gerg or papay".into()),
    };
    for line in io::stdin().lock().lines() {
        let input: Input = serde_json::from_str(&line?)?;
        let conditioned = mass(gas, input.p, input.t)?;
        let uniform = mass(gas, input.p, [283.15; 2])?;
        println!(
            "{}",
            serde_json::json!({"id":input.id,"ports":conditioned,"uniform":uniform})
        );
    }
    Ok(())
}

#[test]
fn reverse_ports_preserves_mass() {
    for gas in [&Gerg2008 as &dyn Eos, &papay().unwrap()] {
        let a = mass(gas, [2e6, 6e6], [283.15, 380.]).unwrap();
        let b = mass(gas, [6e6, 2e6], [380., 283.15]).unwrap();
        assert_eq!(a, b);
        assert!(a > 0.);
        assert!(mass(gas, [0., 6e6], [283.15, 380.]).is_err());
    }
}
