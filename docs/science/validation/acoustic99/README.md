# Characteristic transport on a network of lossless pipes

## Protocol before evaluation

The [review](../review97.md) found point errors in 77 of 141 fine-grid
signals even though the analytical references agreed. Test a separate
Rust solution for **linear** acoustics with exact pipe travel times.
Do not enable it for general gas studies. No calibration on the observed
graphs or changes to the implicit solver's defaults.

At constant wave speed c and area A, with no friction, convection,
gravity, heat transfer or junction storage, write p = p₀ + u + v and
q = Y (u − v), Y = A/c. These characteristics travel downstream and
upstream at speed c. At a node with incoming pressure waves wᵢ, continuity
of pressure gives outgoing amplitudes x − wᵢ. For prescribed injection J,

    x = (J + 2 Σ Yᵢ wᵢ) / Σ Yᵢ .

Use prescribed x at pressure ports. A constant command stays constant.
A jump carries left and right limits separately. With lengths in integer
multiples of c Δt and knots at integer ticks, a piecewise affine signal
is propagated exactly in real arithmetic. Integrate inventory in space
from the two travelling fields. Check it against a separate time integral
of boundary flows, using the right limit at the start of each interval
and the left limit at its end. Never fit a wave speed or round a travel
time to make a run feasible.

### Known graphs

Use all nine [97 inputs](../holdout97/inputs.jsonl) and the existing
analytical reduction at 32 Hz over 8 s, including the four interior
sections on each single pipe. All 257 dates per graph must be present.
Retain the original 5% point and overshoot budgets and 1 g inventory
budget. In addition require absolute errors at most 10⁻⁶ Pa, 10⁻⁹ kg/s
and 10⁻⁷ kg, including the integrated mass defect. Record interruptions.
This is a replay on previously studied graphs, not a second holdout.

### Independent transfer

Set c = 400 m/s, p₀ = 4 MPa and Δt = 1/32 s. Use the same absolute
budgets on both new graphs. Test signals of either sign. Check both
sides of discontinuities and all inventory balances.

1. An unmatched tee. Feed a 200 m pipe of diameter 0.6 m with a held
   pressure step of ±800 Pa at 0.125 s. Branches of 300 and 400 m
   have diameters 0.4 and 0.8 m, each terminated at fixed p₀. At
   0.625 s the junction changes by 2 × 0.36/(0.36+0.16+0.64)
   times the step. The reflected pressure amplitude is the junction
   change minus the incident step. It reaches the source at 1.125 s.
   Before then, the mass increase equals the initial source flow
   times elapsed time since the step. Check that the front has neither
   an early signal nor an intermediate ramp at the junction.
2. A loop with two supplies at equal distances of 125 m from two
   junctions connected by two parallel pipes of 250 m. Use equal
   0.5 m diameters on the two outer pipes, and 0.3 and 0.4 m on
   the internal paths. Drive both supplies with opposite pressure
   changes ramping to ±500 Pa from zero to 0.25 s and then held.
   By antisymmetry the inventory is constant. By area matching
   the pressures are those on a single pipe with opposite boundary
   drives. Check both junctions and the area-weighted flow split
   at all ticks over 5 s, including repeated reflections.

Also refuse a noncommensurate pipe, an unaligned knot, a missing
resource budget, a nonhorizontal network and unsupported equipment.

### Generated graphs

Replay the [78 transformations](../generated78/protocol.md) using the
same 25 m observation grid and 81 comparison dates on the original
domain. At 400 m/s the characteristic calculation takes two 62.5 ms
ticks per reported interval. Scale space and time together as in 78.
Apply the unchanged scorer and reversal checks. Compare every spatial
point on the common dates in the 144 transformed pairs. Require mass
and junction audits at **all** ticks. Keep the 5% and 1 g budgets for
the 534 original signals and 24 inventories. This comparator uses the
same local wave physics, a separate Python implementation and boundary
integration. It tests agreement and transfer. The 97 analytical reduction
and the two new controls above provide independent predictions.

## Results and interpretation

* The unmatched tee reproduces transmission and the reflected arrival
  at the specified ticks for both signs. The two-source loop reproduces
  the two junction pressures, both branch flows and constant total
  inventory through repeated reflections. The input refusals and a
  nonpositive front collision are tested separately.
* On the nine known graphs, all 141 free signals and nine inventories
  meet the original budgets over 257 dates per graph. Maximum differences
  are below 10⁻⁹ Pa, 10⁻¹⁴ kg/s and 10⁻¹⁰ kg. This near-roundoff agreement
  is expected because the analytical reduction solves the same lossless
  propagation problem. It does not imply sensor-level accuracy.
* On the 168 generated runs, all 144 transformation pairs pass. All 534
  free signals and 24 inventories pass the separate code comparison.
  Maximum stage-to-stage and cumulative inventory balance defects are
  below 10⁻¹³ kg, with maximum nodal imbalance below 10⁻¹⁴ kg/s. Both
  codes use the same physical characteristics. The Rust calculation
  integrates inventory over space and the Python one over time.
* The [implicit failures](../generated78/README.md) remain. The grid,
  update rule and numerical work differ. This is not a speed comparison.
  See [physical scales and decision relevance](../impact98.md).

## Use and limits

The [Rust module](../../../../back/crates/gazflow-core/src/transient/characteristic_network.rs)
is a separate low-level calculation. It does not select a solver for
a study or change the web or CLI defaults. Given an existing network
and schedule, call from Rust with explicit caller budgets, for example

```rust
use gazflow_core::transient::characteristic_network::Grid;

let grid = Grid {
    rest_pa: 3e6,
    speed_m_s: 400.,
    tick_s: 1. / 32.,
    max_cells: 4096,
    max_steps: 256,
};
grid.solve(&network, &schedule, |sample| {
    // At pipe 0's inlet, use the right time limit.
    let inlet = sample.point(0, 0).unwrap()[1];
    println!("{} {} {}", sample.time_s, inlet.pressure_pa, sample.linepack_kg);
})?;
```

All inputs start at uniform rest. Supply a connected horizontal pipe
network and an explicit fixed set of pressure ports. The other nodes
take signed mass injections, zero when unspecified. Linear ramps and
held steps may include distinct left limits. A tick must exactly divide
each knot time and c Δt must exactly divide each length in the implemented
binary64 checks. Some decimal inputs will therefore be refused.
An observer sees both temporal limits and can receive an incomplete
prefix on a later error. Always check the returned result.

Each history holds both time limits of the two outgoing waves for
one transit including both ends. Per tick, gathering and scattering
cost linear work in the number of pipes and nodes. The independent
spatial inventory integral and pressure checks cost linear work in
the number of travel cells. The observer need not retain any history.
The solver checks grid states. It cannot certify extrema between ticks.

Use only when the linear equations are justified. This calculation
explicitly assumes zero drag, ignores thermal exchange and catalogue
gas metadata, and does not check operating limits. It does not support
moving boundaries, equipment, conditional actions, gas fronts, general
real gas storage, variable wave speeds or adaptive steps. With other
physics a pressure discrepancy may reflect the model itself.

## Repeat locally

With the repository mounted in Docker, start in `back/`. The
[direct tests](../../../../back/crates/gazflow-core/tests/transient_acoustic99.rs)
check the independent networks. Both offline scorers reject missing
records and return nonzero on failed criteria.

```sh
cargo test --locked --profile validation -p gazflow-core --test transient_acoustic99
cargo test --locked --profile validation -p gazflow-core --test transient_acoustic99 \
  emit_known_graphs -- --ignored --nocapture > /tmp/matched99.log
cargo test --locked --profile validation -p gazflow-core --test generated_networks \
  emit_characteristics99 -- --ignored --nocapture > /tmp/generated99.log
cd ../docs/science/validation
python3 -B acoustic99/check.py /tmp/matched99.log
python3 -B generated78/score.py /tmp/generated99.log --summary
```
