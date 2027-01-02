# Reflected waves under signed nominations

[Reserved protocol](protocol.md) · [Additional experiment](followup.md) · [Input data](cases.json) · [Rust test](../../../../back/crates/gazflow-core/tests/transient_holdout69.rs) · [Archived trajectories](trace.log.gz) · [Independent scorer](score.py)

**None of the four cases meets the full accuracy criteria.** On the
original fine grid both swing cases meet the pressure and flow criteria.
The short pulse exceeds the 5% target at 19 of 21 probes. All four
linepack errors exceed 0.001 kg. A further halving of both increments
reduces the errors but leaves all four inventory failures in place.

This is an analytical comparison and a convergence study for ideal,
isothermal acoustics. The [first protocol](protocol.md) was committed
as `0f87fe3f` before the runs. It crosses two previously unused trees
with two previously unused signed load schedules. The exact solution
propagates waves through every junction by the physical travel delay
and includes all reflections. The test uses no operating measurements,
friction, active stations or thermal relaxation.

The [loop experiment](transfer75.md) uses a separate graph with two paths.
It tests invariance under renaming, reordering and pipe reversal, and
records the response to scaling all injections.

The reference uses `math.fsum` for signed loads, reflected waves and
junction admittances. This retains small residuals under cancellation
and avoids dependence on the built-in summation algorithm across Python
3.11 and 3.12. The archived trajectories and scoring limits are unchanged.

## Original results

The table gives maxima over all 320 step ends at 12.5 m and 62.5 ms.
The relative error and overshoot use each signal's own maximum absolute
excursion from rest. Their maxima can occur at different probes and times.

| Tree and load | Pressure (Pa) | Flow (kg/s) | Largest relative error | Overshoot | Inventory (kg) |
|---|---:|---:|---:|---:|---:|
| Star, swing | 70.00 | 0.06309 | 3.21% | 0.42% | 0.006607 |
| Cascade, swing | 62.17 | 0.05769 | 2.46% | 1.28% | 0.004911 |
| Star, pulse | 598.48 | 0.44018 | 11.87% | 0.00% | 0.037585 |
| Cascade, pulse | 310.88 | 0.38649 | 16.03% | 1.51% | 0.038634 |

For the short pulse the following probes exceed 5%. A single letter
denotes nodal pressure. A pipe followed by a dot and a node denotes
flow at that end, positive in the direction of the pipe identifier.

* Star, all nine probes, `a`, `b`, `c`, `j`, `sj.s`, `sj.j`, `ja.j`, `jb.j`, `jc.j`.
* Cascade, ten of twelve probes, `a`, `b`, `j`, `k`, `sj.s`, `sj.j`, `ja.j`, `jk.j`, `jk.k`, `kb.k`.

Flow at the upstream end of `ja` changes sign between 5 and 10 s in
all runs. At a the exact pressure follows the local injection until
7 s, before reflected waves return. All 24 crossings on the original
fine grid are unique in the expected direction and their intervals
contain the exact times. The maximum absolute interpolated midpoint
bias and width error are both below 0.0001 ms. The sampling intervals
remain 62.5 ms wide. This local timing check cannot establish phase
accuracy after multiple reflections.

## Refinement and counterexamples

Twelve proposed runs stop before advancing because of the inverse CFL
floor. Each case retains six admissible combinations plus a spatial
control at 6.25 m and 125 ms. The comparison below uses the 80 common
step ends on the three grids with paired refinement.

| Tree and load | Maximum pressure error at 50, 25, 12.5 m (Pa) | Maximum flow error at 50, 25, 12.5 m (kg/s) |
|---|---|---|
| Star, swing | 180.18, 115.64, 70.00 | 0.15271, 0.10296, 0.06309 |
| Cascade, swing | 191.81, 126.34, 62.17 | 0.12735, 0.06886, 0.05769 |
| Star, pulse | 1821.57, 849.93, 598.48 | 1.52191, 0.56176, 0.44018 |
| Cascade, pulse | 1312.31, 558.43, 310.88 | 1.69330, 0.63771, 0.38649 |

The aggregate maxima hide two failures on the cascade with swing.
On the final halving, the error at `jk.k` increases from 0.05427 to
0.05769 kg/s and at `kb.k` from 0.05590 to 0.05648 kg/s. The other
40 signals improve at both stages. At a fixed mesh, shortening the
step improves 125 of 126 comparisons. The exception is `jk.k` at
12.5 m and 125 to 62.5 ms. At a fixed step, refining only the mesh
fails to decrease the error in 163 of 168 comparisons, including the
extra spatial control. The scorer lists every affected probe by grid.

The [work package 68 comparison](../../model/refinement68.md) gives
`unresolved` on both axes in every case. The scorer independently checks
the changes of sign, noncontracting differences and maxima from the
archived samples. The table shows the largest absolute differences
between the 12.5 m, 125 ms candidate and each finer control, compared
at the corresponding pilot times. Every row also exceeds the targets
of 5 Pa, 0.001 kg/s and 0.001 kg in both directions.

| Tree and load | Space, Pa | Space, kg/s | Space, kg | Time, Pa | Time, kg/s | Time, kg |
|---|---:|---:|---:|---:|---:|---:|
| Star, swing | 16.24 | 0.02036 | 0.002949 | 128.10 | 0.11486 | 0.021815 |
| Cascade, swing | 18.38 | 0.01626 | 0.001724 | 116.69 | 0.10407 | 0.014234 |
| Star, pulse | 142.83 | 0.09715 | 0.017719 | 899.57 | 0.73305 | 0.111881 |
| Cascade, pulse | 113.57 | 0.13973 | 0.020749 | 590.27 | 0.78611 | 0.122798 |

## Additional halving

After seeing the original results, we registered the
[additional test](followup.md) in `675b6fc4`. Using 6.25 m and
31.25 ms improves all 42 signals at the 80 shared times. At all
640 step ends the pulse still fails at every star probe and at eight
cascade probes. Only `b` and `jk.k` clear their previous failures.
Overshoot stays below 1.28% and all early crossing tests pass.

| Tree and load | Pressure (Pa) | Flow (kg/s) | Largest relative error | Inventory (kg) |
|---|---:|---:|---:|---:|
| Star, swing | 45.07 | 0.04008 | 1.81% | 0.002649 |
| Cascade, swing | 42.65 | 0.02914 | 1.53% | 0.001841 |
| Star, pulse | 366.10 | 0.26307 | 7.57% | 0.015172 |
| Cascade, pulse | 207.54 | 0.25153 | 10.70% | 0.016058 |

## Why a closed balance can still miss the inventory

The solver conserves mass for its computed boundary flows. With pressure
held fixed at s, the supply flow responds to returning waves. Integrating
the supply error by endpoint trapezoids accounts for most of the inventory
discrepancy at each peak. The residual term includes the difference between
the internal stages and endpoint integration. It cannot isolate a single
source of discretization error. The analytical boundary integral is exact
on these grids. All quantities after time in the table are in kg.

| Case and step (ms) | Peak time (s) | Signed error | Integrated supply error | Residual term | Maximum absolute supply integral error | Maximum absolute residual term | Maximum absolute cumulative balance defect |
|---|---:|---:|---:|---:|---:|---:|---:|
| Star, swing, 62.5 | 12.0625 | 0.006607 | 0.006491 | 0.000116 | 0.006655 | 0.000345 | 5.29e-12 |
| Cascade, swing, 62.5 | 15.0625 | 0.004911 | 0.005114 | -0.000203 | 0.005114 | 0.000355 | 5.74e-12 |
| Star, pulse, 62.5 | 13.5625 | -0.037585 | -0.037514 | -0.000071 | 0.037514 | 0.002041 | 7.65e-12 |
| Cascade, pulse, 62.5 | 15.0625 | -0.038634 | -0.039033 | 0.000399 | 0.039033 | 0.001796 | 3.53e-12 |
| Star, swing, 31.25 | 18.03125 | 0.002649 | 0.002657 | -0.000008 | 0.002657 | 0.000087 | 6.35e-12 |
| Cascade, swing, 31.25 | 16.03125 | -0.001841 | -0.001785 | -0.000056 | 0.001859 | 0.000090 | 6.93e-12 |
| Star, pulse, 31.25 | 13.53125 | -0.015172 | -0.015126 | -0.000046 | 0.015126 | 0.000518 | 2.17e-11 |
| Cascade, pulse, 31.25 | 15.03125 | -0.016058 | -0.016114 | 0.000056 | 0.016114 | 0.000460 | 1.15e-11 |

Across the 32 trajectories, the largest absolute per-step and signed
cumulative defects are 6.02e-12 and 2.17e-11 kg. Nodal continuity holds
to 8.89e-16 kg/s. These checks cover 6,720 step ends.

## Replay

From the repository root, use Python 3.10 or later. The eight tests
verify the input and archive fingerprints, analytical checks, rejection
paths and observed failures. The scorer returns **1** for the measured
accuracy or convergence failures and writes the complete JSON report.
Malformed or incomplete inputs raise an exception.

```sh
d=docs/science/validation/holdout69
python3 -B -m unittest discover -s "$d" -v
python3 -B "$d/score.py" > /tmp/holdout69.json
```

For a new simulation use the [Docker launcher](../../../testing/cpu-budget.md)
with the backend image ready. The default Rust smoke test runs the coarse
cascade pulse. The two longer tests below check grids, signs and balances.
Run them serially to keep each JSON record on its own line.

```sh
python3 -B scripts/cpu/budget.py --workers 1 -- env GAZFLOW_HOLDOUT69=1 \
  cargo test --locked --profile validation -p gazflow-core --test transient_holdout69 \
  -- --ignored --nocapture --test-threads=1 > /tmp/holdout69.log
python3 -B docs/science/validation/holdout69/score.py /tmp/holdout69.log > /tmp/replay69.json
```

The archive contains just the lines beginning with `H69 `, compressed with
`gzip -n -9`. Each sample gives time, absolute nodal pressures, oriented pipe
end flows, linepack, step defect and signed cumulative defect in SI units.
The four additional records contain the refinement indicators. To score
only the first campaign, filter the Rust tests with
`signed_nominations_on_reserved_trees` and pass `--original-only` to the scorer.
