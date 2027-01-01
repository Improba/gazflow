# Choosing a grid for linear acoustic transients

[Protocol frozen at `c77a9ffc`](protocol.md) · [Reserved loop](reserved.json) ·
[Rust implementation](../../../../back/crates/gazflow-core/src/transient/dispersion.rs) ·
[Experiment](../../../../back/crates/gazflow-core/tests/transient_dispersion82.rs) ·
[Independent checks](evaluate.py)

## Using the screen

For horizontal, frictionless, isothermal acoustics with a constant wave
speed, supply alternative fixed TR-BDF2 steps and global cell length caps.
Include all pipe lengths and mandatory dates, including zero and the end.
Select frequencies **before** running the solver. Cover the time scales of
interest, even if a candidate then fails its Nyquist check.

```rust
use gazflow_core::transient::dispersion::{Grid, Screen};

let screen = Screen {
    speed_m_s: 400.,
    lengths_m: &[625.],
    dates_s: &[0., 0.5, 1.],
    frequencies_hz: &[1.],
    min_step_s: 0.001,
    max_cells: 1024,
    max_steps: 1280,
};
let trials = [25., 29.].map(|max_cell_length_m| Grid {
    step_s: 0.125, max_cell_length_m,
});
let choice = screen.choose(&trials).unwrap();
assert_eq!(choice.cells, 22);
assert!(choice.grid.step_s > choice.floor_s);
```

Use `assess(grid)` to retain each refusal or score. With no feasible
trial, `choose` returns `None`. Use the selected `max_cell_length_m` in
`SteadyConfig` without `pipe_cells` overrides and the selected `step_s`
as the nonadaptive `StepControl.max_seconds`. Check the actual counts,
accepted dates, integrator and inverse Courant floor after solving.
The screen requires exact floating-point alignment, so a decimal schedule
can be rejected. It does not configure the solver, certify feasibility for
variable speeds, handle events or relax any production limits.

## Why the scores change

On a uniform pipe the two characteristic variables obey advection at
speeds ±c. A right-going spatial Fourier mode has the factors
(exp(i k Δx) − 1)/Δx for the difference and (exp(i k Δx) + 1)/2 for
the average. Dividing gives 2i tan(k Δx/2)/Δx. Applying the trapezoidal
and BDF stages to this derivative yields the [registered multiplier](protocol.md).
The opposite direction has the conjugate multiplier and the same score.

For z = 2πf Δt, u = ax and v = (1 − 2a)x, the phase lag per step is
z − atan(v) − 2 atan(u). The amplitude satisfies
|R|² = 1 − (u²/(1 + u²))². The implementation separates the small
differences from the leading linear phase and uses a logarithm accurate
near unit amplitude. Positive lag denotes a slower numerical oscillation.
The leading phase terms at fixed Courant number C are

```text
lag = z³ [ ((1 − 2a)³ + 2a³)/3 − 1/(12 C²) ] + O(z⁵).
```

At fixed step a smaller cell raises C, reducing the compensation from
spatial dispersion. The score weighs this effect alongside attenuation.
It measures the worst complex logarithmic error **per second** on the
sampled modes. The error for a forced network also depends on boundary
conditions, topology, reflections and frequencies absent from the sample.

## Selection before trajectory comparison

The [independent calculation](evaluate.py) uses a complex logarithm to
check the Rust phase and decay rates, limiting mode, realized cell counts,
inverse Courant floor, refusals and selection. Here all phases are inside
the principal branch. The candidate order follows the protocol, starting
at index zero. The first target for a given step is 99% of the strict
inverse CFL cell length limit. It wins on all four geometries, at the
shortest step affordable for that geometry. The sample does not establish
a general optimum.

| Geometry | Feasible / 16 | Step (ms) | Selected cells | Same-step control cells | Selected score (1/s) |
|---|---:|---:|---:|---:|---:|
| Star | 11 | 31.25 | 636 | 736 | 0.024585 |
| Cascade | 11 | 31.25 | 719 | 832 | 0.024585 |
| Known loop | 15 | 15.625 | 873 | 1008 | 0.006191 |
| Reserved loop | 15 | 15.625 | 859 | 992 | 0.006272 |

The two tree profiles share each geometry. Of 96 candidate assessments,
22 exceed 1024 cells. The 1280-step budget is four times the one in
[80](../precision80/README.md). E and the selected solves have different
costs. The target Courant 2 control isolates a mesh change at the same
time step.

## Accuracy against the analytical delay solution

On the five known cases, the selected grids reduce all 55 local maximum
absolute errors and all five inventory errors against **both** E and the
same-step control. On the reserved loop all 15 local errors and the one
inventory error also decrease. There are no increases or ties on either
calendar. At equal steps the selected grids use 13% to 14% fewer cells.
These are comparisons with the independent [delay model](../holdout69/acoustics.py)
for constructed inputs, without laboratory or operating network data.

**Only the known loop with the selected grid meets all the registered
limits.** The reserved loop misses the inventory limit at 1.009170 g.
Its 15 local signals all pass. On the trees the two pulse cases retain
15 failing signals and all four inventories still exceed 1 g.

Each triple below gives E / same-step control / selection at 64 Hz.
Errors include linear output interpolation. Counts refer to point errors
exceeding 5% of each probe's own exact excursion from rest. The last
column shows the worst such relative error on the selected grid.

| Case | Pressure (Pa) | Flow (kg/s) | Inventory (g) | Failed signals | Worst selected |
|---|---:|---:|---:|---:|---:|
| Star swing | 62.05 / 45.07 / 38.69 | 0.05537 / 0.04008 / 0.03450 | 5.128 / 2.734 / 1.983 | 0 / 0 / 0 | 1.57% |
| Cascade swing | 49.61 / 42.65 / 33.34 | 0.04659 / 0.02914 / 0.02690 | 4.074 / 1.980 / 1.481 | 0 / 0 / 0 | 1.19% |
| Star pulse | 517.72 / 366.10 / 314.36 | 0.36686 / 0.26307 / 0.22093 | 28.098 / 15.172 / 10.939 | 9 / 9 / 7 | 6.50% |
| Cascade pulse | 295.80 / 207.54 / 182.49 | 0.35746 / 0.25153 / 0.21866 | 30.370 / 16.058 / 11.726 | 9 / 8 / 8 | 9.41% |
| Known loop | 94.81 / 45.02 / 28.93 | 0.06226 / 0.03451 / 0.03002 | 8.241 / 1.318 / 0.837 | 4 / 0 / 0 | 2.75% |
| Reserved loop | 215.92 / 82.08 / 65.83 | 0.12157 / 0.04610 / 0.04418 | 7.746 / 1.349 / 1.009 | 8 / 0 / 0 | 2.94% |

The largest overshoot beyond an exact signal range is 2.42% on E and
0.96% on the selected grids. Sampling only the E endpoints misses the
failure at k on the reserved loop. The other point verdicts are unchanged.
The 64 Hz calendar also exposes inventory differences missed at 32 Hz
in 80. For example, on E for the star pulse, the observed error increases
from 27.656 g to 28.098 g. Neither sampling rate bounds continuous error.

All 18 trajectories complete, with 9,856 accepted steps and no substitutions.
The maximum absolute nodal residual is below 9 × 10⁻¹⁶ kg/s. Step and
signed cumulative mass defects are below 6.12 × 10⁻¹² and 2.17 × 10⁻¹¹ kg.
These conservation checks coexist with the inventory failures above.

## Supply fronts

All 36 directed crossings have a unique bracket containing the exact
time. All 12 fronts meet the 62.5 ms midpoint and 125 ms width limits.
Positive errors mean late arrival or a wider 10% to 90% transition.
Each pair gives rise / fall. The small interpolated offsets do not reduce
the uncertainty interval, one full time step in each run.

| Loop and grid | Bracket (ms) | Midpoint error (ms) | Width error (ms) |
|---|---:|---:|---:|
| Known E | 62.5 | -3.175 / -3.300 | 4.003 / 7.159 |
| Known control | 15.625 | 0.248 / 0.247 | -5.525 / -5.456 |
| Known selected | 15.625 | 0.018 / 0.018 | -4.089 / -4.095 |
| Reserved E | 62.5 | -3.167 / -3.279 | 0.774 / 1.768 |
| Reserved control | 15.625 | 0.166 / 0.166 | -4.774 / -4.792 |
| Reserved selected | 15.625 | -0.025 / -0.025 | -3.352 / -3.352 |

On the reserved loop both absolute width errors increase from E despite
lower point errors and a smaller phase bias. The first fronts cannot
certify later reflections, switching or inventory accuracy.

## Reproduction

Run at repository root with the backend Docker image available.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation -p gazflow-core --test transient_dispersion82 -- --include-ignored --nocapture --test-threads=1 > /tmp/dispersion82.log
python3 -B docs/science/validation/dispersion82/test_evaluate.py
python3 -B docs/science/validation/dispersion82/evaluate.py /tmp/dispersion82.log > /tmp/dispersion82.json
```

The [report](results.json) retains all trial assessments or refusals,
the exact excursion for every free signal and the maximum absolute errors
in Pa, kg/s and kg. Pipe indices in the screen follow lexicographic pipe
identifier order. The `accepted` calendar includes departure and all solver
endpoints, while `dense` includes the numerical solution interpolated at
64 Hz. Relative errors and overshoot are fractions. A flow label such as
`ja.a` names a pipe and observation end, with flow signed along the stored
orientation. The three `balance` maxima give nodal residual in kg/s, step
defect in kg and signed cumulative defect in kg, each in absolute value.
The scorer reuses the [80 checks](../precision80/score.py) with explicit
sampling, grid and window parameters. To repeat the historical regression,
follow [80 reproduction](../precision80/README.md#reproduction).
