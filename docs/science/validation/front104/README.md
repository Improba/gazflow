# Is more spatial resolution enough at a gas front?

**The mean improves on all three geometries. Local consistency can
worsen.** Use the [cell audit](../../../../back/crates/gazflow-core/src/transient/study/coupling_audit.rs)
with the whole-pipe comparison when composition and temperature vary
together. A pressure threshold at one location cannot be cleared from
a pipe average alone.

[Initial protocol](protocol.md) · [Transfer protocol](transfer.md) ·
[Scorer](score.py) · [All 76 records](results.json)

## What is measured

The Rust method `TransientStepper::ideal_cell_pressure_audit` reads an
accepted thermal state with explicit molecular composition and ideal
gas. It returns one row per cell, in stored pipe order. It splits a
parcel spanning cells by overlap on the same mass coordinate used by
the solver. The additional traversal costs linear time in cells and
parcels. It makes no solver changes.

* `defect_pa`, Dᵢ, compares hydraulic mean pressure with Σ mRT / Vᵢ.
  A positive value means the hydraulic pressure is higher.
* `covariance_pa`, Cᵢ, measures the term lost in replacing the mean
  of RT by the product of means. `heterogeneous` records distinct
  compositions in the cell. It says nothing about a detection limit.
* Dᵢ + Cᵢ compares with that product of means. A small remainder
  explains a discrepancy numerically. It does not show that nature
  follows either mixing assumption. E compares the whole-volume
  hydraulic mean with the independent [slow-fill limit](../../model/coupling101.md).

For one sharp interface and bounded density, R and T, the absolute
contribution of its cell's covariance to the pipe mean is at most
ρᵢ ΔR ΔT / (4 N) with N uniform cells. Cauchy-Schwarz bounds the
covariance by the product of standard deviations, each at most half
its range. This explains why a local defect may remain large even as
the mean improves. Multiple mixed cells contribute separately. This
bound applies to C alone.

## Reversal in one pipe

All 72 runs completed, including 2,688 accepted steps. The 1 kPa
synthetic screen on both D and E passed for 60 runs at the final
instant and 60 over the entire sampled history. All 12 failures used
one or four cells. Even the largest sampled |E| with eight cells was
982 Pa, close to the test margin. Eight cells is not a general rule.

The table holds the step at 156.25 ms and shows the results at 10 s.
E and D are signed. Peak |E| includes every earlier accepted step.
The equal-density inlet temperature was about 273.77 K.

| Inlet | Cells | E (Pa) | D (Pa) | Peak absolute E (Pa) | Max absolute Dᵢ (Pa) | Max absolute Dᵢ + Cᵢ (Pa) |
|---|---:|---:|---:|---:|---:|---:|
| Methane | 1 | 0.23 | 0.21 | 1.05 | 0.21 | 0.21 |
| Methane | 64 | 0.23 | 0.21 | 0.43 | 13.49 | 13.49 |
| Blend, equal density | 1 | 2,008.02 | 1,798.99 | 2,008.02 | 1,798.99 | 0.22 |
| Blend, equal density | 64 | 108.43 | 97.24 | 116.32 | 6,208.44 | 14.84 |
| Blend, 285 K | 1 | 1,187.27 | 1,067.03 | 1,187.27 | 1,067.03 | 0.23 |
| Blend, 285 K | 64 | 66.37 | 59.79 | 66.37 | 3,812.54 | 15.99 |
| Blend, 315 K | 1 | −1,006.67 | −888.29 | 1,006.67 | 888.29 | 0.28 |
| Blend, 315 K | 64 | −11.67 | −9.43 | 63.72 | 620.67 | 19.47 |

One cell contained both gases at the end of each finest blend run.
At 64 cells, changing from 32 to 64 steps moves final E by at most
1.34 Pa across the blends. For the hot blend the coarser time step
looks better at 10 s. Refinement does not ensure monotonic improvement.
The largest pressure spread across the final hydraulic grid of the
three finest runs was 9.27 Pa. A 6.21 kPa local consistency defect
is **not** an observed pressure gradient or sensor error.

Every run passed the existing mass, species and hydraulic energy checks.
The cumulative hydraulic energy defect stayed below 1 µJ. Reconstructing
internal energy directly from the parcels changes the balance by V ΔD.
At equal inlet density this leaves +50.87 kJ with one cell and +2.75 kJ
with 64 cells at the finest step, against about 54.75 MJ injected.
The difference is material to the pressure diagnostic even with exact
bookkeeping. Each run used one numeric factorization. The maximum
inverse Courant floor was 0.1201 s (rounded up). Increasing cell count
still increases the size and cost of each solve.

## Transfer across layouts

At 285 K the volume mean discrepancy decreased on both [reserved
circuits](transfer.md). All 256 additional steps passed the balance
checks. Both coarse circuits already met the 1 kPa screen. The finer
grids increase confidence in the mean, without reversing that decision.

| Circuit | Cells | Final E (Pa) | Final D (Pa) | Peak absolute E (Pa) | Largest final absolute Dᵢ (Pa) |
|---|---:|---:|---:|---:|---:|
| Fork | 3 | 848.48 | 762.18 | 848.48 | 1,424 |
| Fork | 72 | 54.20 | 48.91 | 83.84 | 3,605 |
| Diamond | 4 | 898.83 | 807.54 | 898.83 | 2,109 |
| Diamond | 88 | 97.50 | 87.73 | 97.50 | 3,783 |

These are synthetic independent geometries, one ideal-gas law and
one reversal family. Before changing the storage law, compare volume
and compression work allocation across parcels against a physical
front measurement. No evidence here identifies the actual mixing rate.

## Replay

From `back/` in Docker, capture the [single-pipe](../../../../back/crates/gazflow-core/tests/transient_coupling_audit/front104.rs)
and [network](../../../../back/crates/gazflow-core/tests/transient_coupling_audit/transfer.rs)
runs in one file.

```sh
cargo test --locked -p gazflow-core --test transient_coupling_audit -- --include-ignored --nocapture --test-threads=1 > /tmp/front.log
python3 -B ../docs/science/validation/front104/score.py /tmp/front.log
```

The scorer rejects incomplete traces and reports unsuccessful transfer
or refusals separately from the pressure screens. The unrounded results
retain signs and use SI units. The equal-density and pure methane rows
are identified by inlet temperature as specified in the protocol.
