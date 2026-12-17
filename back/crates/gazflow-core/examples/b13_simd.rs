//! Isolated Euler continuity arithmetic after packing. The production oracle stays unchanged.
#![forbid(unsafe_code)]

use std::hint::black_box;
use std::time::Instant;

use gazflow_core::{
    elements::pipe::{IsothermalGas, PipeCell, PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    transient::pipe::{PipeHistory, PipePorts, euler_box},
    units::Temperature,
};
use serde_json::json;
use sha2::{Digest, Sha256};

const SIZE: usize = 3533;
const REPETITIONS: usize = 2000;
const DT: f64 = 20.0;
type Columns = [Vec<f64>; 7];

// One independent value per cell. Keep the two endpoint differences and the
// signed flow difference in the same order as PipeForcing::euler and box_with_forcing.
#[inline(never)]
fn continuity_batch(columns: &Columns, out: &mut [f64]) {
    let n = out.len();
    let [rate, left, old_left, right, old_right, inlet, outlet] =
        columns.each_ref().map(|column| &column[..n]);
    for i in 0..n {
        let change = (left[i] - old_left[i]) + (right[i] - old_right[i]);
        out[i] = rate[i] * change + (outlet[i] - inlet[i]) + 0.0;
    }
}

fn prepare() -> (Columns, Vec<f64>) {
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let gas = IsothermalGas::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap())
        .with_constant_viscosity(1.0e-5)
        .unwrap();
    let mut columns: Columns = std::array::from_fn(|_| Vec::with_capacity(SIZE));
    let mut expected = Vec::with_capacity(SIZE);
    for i in 0..SIZE {
        let cell = PipeCell {
            length_m: 200.0 + (i % 41) as f64 * 30.0,
            diameter_m: 0.4 + (i % 13) as f64 / 40.0,
            roughness_m: 0.0,
            elevation_change_m: 0.0,
            efficiency: 1.0,
            friction: PipeFriction::Frictionless,
        };
        let pressure = 4e6 + ((i * 43) % 211) as f64 * 2300.0;
        let flow = (i % 33) as f64 - 16.0;
        let current = PipePorts {
            pressure_pa_abs: [pressure, pressure + flow * 123.0],
            mass_flow_kg_s: [flow, flow * 0.91],
        };
        let [left, right] = PipeHistory::from_ports(current, &gas).unwrap().density_kg_m3;
        let previous = PipeHistory {
            density_kg_m3: [left + 0.002 * flow, right - 0.003 * flow],
            mass_flow_kg_s: [-flow, -flow],
        };
        let result = euler_box(&cell, current, previous, DT, &gas, false).unwrap();
        expected.push(result.continuity_kg_s);
        let area = std::f64::consts::PI * cell.diameter_m.powi(2) / 4.0;
        let values = [
            0.5 * area * cell.length_m / DT,
            left,
            previous.density_kg_m3[0],
            right,
            previous.density_kg_m3[1],
            current.mass_flow_kg_s[0],
            current.mass_flow_kg_s[1],
        ];
        for (column, value) in columns.iter_mut().zip(values) {
            column.push(value);
        }
    }
    (columns, expected)
}

fn check(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (&a, &b)) in actual.iter().zip(expected).enumerate() {
        assert!(a.is_finite() && a.to_bits() == b.to_bits(), "cell {i}: {a} versus {b}");
    }
}

fn main() {
    let (columns, expected) = prepare();
    let mut out = vec![f64::NAN; SIZE];
    for n in (0..=17).chain([63, 64, 65, 127, 128, 129, SIZE]) {
        out.fill(f64::NAN);
        continuity_batch(&columns, &mut out[..n]);
        check(&out[..n], &expected[..n]);
        assert!(out[n..].iter().all(|v| v.is_nan()));
    }

    let start = Instant::now();
    for _ in 0..REPETITIONS {
        continuity_batch(black_box(&columns), black_box(&mut out));
    }
    let elapsed_ns = start.elapsed().as_nanos();
    check(&out, &expected);
    let mut hash = Sha256::new();
    for value in out {
        hash.update(value.to_le_bytes());
    }
    println!(
        "{}",
        json!({
            "cells": SIZE,
            "repetitions": REPETITIONS,
            "elapsed_ns": elapsed_ns,
            "results_sha256": format!("{:x}", hash.finalize()),
        })
    );
}
