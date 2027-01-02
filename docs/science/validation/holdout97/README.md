# Do matched branches preserve travelling waves?

[Protocol frozen in `b23d7eae`](protocol.md) · [Generator](generate.py) ·
[Inputs](inputs.jsonl) · [Rust experiment](../../../../back/crates/gazflow-core/tests/transient_holdout97.rs) ·
[Independent scorer](score.py) · [Archived trajectories](trace.log.gz)

**The full campaign fails.** Inserting four zero-load junctions preserves
all six single-pipe solutions within the structural budgets. Replacing
sections by matched branches passes four of six comparisons. Halving
both grid increments reduces all 141 local errors and all nine inventory
errors on common dates. On the fine grid, 77 local signals still exceed
5% and every inventory exceeds the 1 g error limit.

The 18 runs used candidate `a6348e46` without retuning. This is an
analytical comparison and a joint refinement check for ideal linear
acoustics with matched areas and travel distances. It does not validate
arbitrary junctions, friction, real gas, active equipment or field accuracy.

## What changes and what stays fixed

The [derivation](protocol.md#hypothesis-and-independent-solution) gives a
reference for every measured signal on each graph. Splitting one pipe
into five checks the effect of replacing four grid points with zero-load
junctions. The matched graph also replaces the middle sections with
branches of unequal areas. In the braid, each incoming branch connects
to both outgoing branches. Every internal junction preserves total area.
The pressure wave at a given distance from the supply is the same on
all paths. A branch takes its area fraction of the total mass flow.

| Family | Route length (m) | Diameter at supply (m) | First withdrawal peak (kg/s) | One-way delay (s) | Matched graph pipes |
|---|---:|---:|---:|---:|---:|
| Fork | 637.5 | 0.500 | 1.875 | 1.59375 | 7 |
| Fan | 712.5 | 0.750 | −1.750 | 1.78125 | 9 |
| Braid | 912.5 | 1.125 | 1.750 | 2.28125 | 10 |

Each delay falls halfway between two coarse dates. The exact solution
uses the actual distance, including at the four interior sections of
the single pipe. The linepack calculation integrates the prescribed
withdrawal and its reflected images from rest. A closed numerical mass
balance alone gives no bound on this error.

## Structural equivalence

Compare each transformed solution with the single pipe at the same
resolution. Each row gives the worst absolute gaps over three pairs,
after multiplying the reference flow by the branch area fraction.

| Change | Step (ms) | Pairs within budget | Pressure (Pa) | Flow (kg/s) | Inventory (kg) |
|---|---:|---:|---:|---:|---:|
| Serial | 62.50 | 3/3 | 3.07e-8 | 2.57e-11 | 1.09e-11 |
| Serial | 31.25 | 3/3 | 2.05e-8 | 2.37e-11 | 2.73e-12 |
| Matched graph | 62.50 | 2/3 | 2.80e-5 | 1.56e-8 | 2.62e-9 |
| Matched graph | 31.25 | 2/3 | 2.94e-5 | 1.43e-8 | 4.10e-9 |

Both failures concern **supply flow on the fork**. Its gaps are above
10⁻⁸ kg/s on both grids. No pressure or inventory gap exceeds 0.001 Pa
or 10⁻⁷ kg respectively. The paired experiment alone cannot isolate the
cause of the flow gaps.

## Accuracy against the image solution

The table gives maxima on each grid's own dates. The three representations
have the same maxima to the precision shown. Counts of local signals
over budget are given separately in single / serial / matched order.
Some probes observe the same physical signal at different ports. Counts
therefore describe test coverage, not independent samples.

| Family | Step (ms) | Pressure (Pa) | Flow (kg/s) | Peak error | Overshoot | Inventory (g) | Local failures |
|---|---:|---:|---:|---:|---:|---:|---|
| Fork | 62.50 | 1046.25 | 0.39029 | 14.464% | 2.932% | 42.0321 | 8/10 · 10/14 · 12/19 |
| Fork | 31.25 | 559.09 | 0.26655 | 6.920% | 1.035% | 17.6106 | 2/10 · 3/14 · 3/19 |
| Fan | 62.50 | 1416.93 | 1.05816 | 40.304% | 7.989% | 67.2737 | 10/10 · 14/14 · 24/24 |
| Fan | 31.25 | 767.91 | 0.74234 | 21.843% | 3.281% | 32.6158 | 10/10 · 14/14 · 24/24 |
| Braid | 62.50 | 166.71 | 0.54827 | 15.665% | 6.781% | 50.8118 | 10/10 · 14/14 · 26/26 |
| Braid | 31.25 | 92.18 | 0.26277 | 7.508% | 4.398% | 16.9846 | 5/10 · 6/14 · 10/26 |

On the coarse grid 128 of 141 signals exceed the point error budget
and 24 also exceed the overshoot budget. On the fine grid no overshoot
exceeds 5%, yet all 48 signals on the fan remain outside the point error
budget. The worst relative discrepancy there is at the terminal pressure.
The two meshes have the same Courant number of 2. Improvement on their
129 common dates establishes neither independent time and space orders
nor a bound between samples.

## Conservation and fixed pressure

All 3,456 requested steps completed with no reductions and all 18 supply
flows reversed. The largest nodal imbalance is 8.89 × 10⁻¹⁶ kg/s or
less. Absolute step and signed cumulative mass defects are below
3.70 × 10⁻¹¹ kg and 4.64 × 10⁻¹⁰ kg. All 18 analytical inventory
checks fail despite those balances.

**Exact supply pressure equality fails in every run.** At 42 of 3,474
observations including rest, the pressure differs from 3 MPa by one
binary64 spacing (4.66 × 10⁻¹⁰ Pa). The first scoring pass stopped on
this check. The scorer now records each offending date and continues
scoring the unchanged archive with zero tolerance. No simulation was
repeated. A subsequent diagnostic applies the [schedule interpolation](../../../../back/crates/gazflow-core/src/transient/schedule.rs)
`(1-w)*p0 + w*p0` at each date. It reproduces every observed supply
pressure exactly. This diagnostic leaves the original failure in place.

The [subsequent interpolation study](constant-boundaries.md) keeps this
result separate from the experimental replay and two independent networks. The candidate
failed an active station startup and was withdrawn.

## Replay

Run from the repository root with Python 3.10 or later. The controls
exercise a separate one-second pipe, exact boundary integration, a passing
synthetic trace, fine-only perturbations, interruptions and malformed
samples. A successful test suite establishes no trajectory verdict.

```sh
dir=docs/science/validation/holdout97
python3 -B "$dir/test_holdout97.py"
python3 -B "$dir/score.py" > /tmp/holdout97.json
```

The scorer returns status 1 for the archived failures. The archive
contains only lines beginning with `H97 `, compressed with `gzip -n -9`.
Its SHA-256 is `edcd0d2656f5b0f1cba141f6a442a9caceb8e077e1b6fe0655d1d85739f2ba5e`.

For new simulations run the ignored test in Docker with a single test
thread, then pass the resulting log to the scorer. For the historical
trajectories use solver revision `a6348e46` and score with the current
scorer (`fa6c01ea` or later). The current solver retains the
original interpolation. Revision `5ddb1277` is the withdrawn experiment.

```sh
python3 -B scripts/cpu/budget.py --workers 1 -- \
  cargo test --locked --profile validation -p gazflow-core --test transient_holdout97 \
  emit_matched_networks -- --ignored --nocapture --test-threads=1 > /tmp/holdout97.log
python3 -B docs/science/validation/holdout97/score.py /tmp/holdout97.log
```

Each `H97 ` record gives the case, steps per second and either the
interruption reason or cell counts and observations. Each row gives
seconds, probe values, total inventory, step mass defect and signed
cumulative mass defect. Masses are in kg. In the JSON report `p.node`
means absolute pressure in Pa and `q.pipe.node` means flow in kg/s at
that end, positive along the pipe. On the single pipe, `p.x1` through
`p.x4` and `q.x1` through `q.x4` are interior observations. Relative
errors and overshoot are fractions. A null paired result indicates an
unavailable comparison. The full report lists affected probes and the
fine-grid errors on the 129 shared dates for the refinement check.
