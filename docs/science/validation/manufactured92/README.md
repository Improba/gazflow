# Manufactured hydraulic residuals on smooth fields

[Protocol frozen at `354ba2d2`](protocol.md) ·
[Regression](../../../../back/crates/gazflow-core/src/elements/pipe/manufactured92.rs) ·
[Stage residuals](../../../../back/crates/gazflow-core/src/transient/pipe.rs)

All 120 adjacent-pair checks passed. The minimum orders were **1.8993**
in space and **0.9895** (Euler), **1.9914** (TR) and **1.9906** (BDF)
in time. The predeclared minima were 1.8 except for Euler in time (0.9).

This V3 check measures the local error of the discrete equations when the
**exact** pressure and flow are supplied. Continuity C is a mass rate per
metre in kg/(m s). Momentum M is a flow rate derivative in kg/s². Using
those units removes the spurious factor of cell length that would make
the raw residuals appear to gain one order in space.

The two distributed sources come from differentiating prescribed fields.
The test subtracts them from converted stage residuals outside the solver.
Euler, the trapezoidal stage (TR) and the final BDF stage use exact
histories. This isolates each stencil, including the old momentum rate
used by TR. The production solver receives no new source terms or options.

## Reproduction

From the repository root, run

```bash
docker compose run --rm --no-deps back cargo test --locked \
  -p gazflow-core --lib manufactured92 -- --nocapture
```

Each of the 26 records gives one sign, convection setting and level.
The error array contains `[[C, M], [C, M], [C, M]]` in Euler, TR and BDF
order. A record gives the maximum absolute value of each defect across
all cells and starting times at this level. The order for each adjacent
pair is log₂(coarse/fine) for the **same** sign, setting, stage and
equation. The tables report the larger error across signs per level and
the smallest order across signs and pairs.

## Isolation in space

The affine time dependence removes temporal truncation for all three
stages even though friction varies nonlinearly. Every level covers a
4 km incline with a 120 m rise. The 2 s step stays fixed. The sign
of flow is constant within a run.

| Equation | Convection | Stage | 250 m | 125 m | 62.5 m | 31.25 m | Min. order |
|---|---|---|---:|---:|---:|---:|---:|
| C | Off or on | Euler, BDF | 2.14482e-3 | 5.60011e-4 | 1.41039e-4 | 3.52648e-5 | 1.9255 |
| C | Off or on | TR | 2.10929e-3 | 5.51740e-4 | 1.39057e-4 | 3.47803e-5 | 1.9285 |
| M | Off | Euler, BDF | 0.621710 | 0.159103 | 0.0397999 | 0.00997883 | 1.9131 |
| M | Off | TR | 0.605119 | 0.157110 | 0.0393243 | 0.00985711 | 1.9126 |
| M | On | Euler, BDF | 0.606011 | 0.157902 | 0.0396033 | 0.00991673 | 1.8993 |
| M | On | TR | 0.587093 | 0.155253 | 0.0392215 | 0.00981180 | 1.9040 |

Euler and BDF both sample the final state and agree at the precision
shown. Convection affects only momentum. The smallest order occurs on
the 250 to 125 m pair for positive flow with convection. The largest
sampled inverse Courant floor is 0.322749 s without convection and
0.331344 s with convection, below the TR-BDF2 weight of 0.585786 s.

## Isolation in time

A spatially uniform oscillation on one horizontal 25 m cell eliminates
spatial truncation. These are isolated samples at 16 phases with both
signs of flow. Convection is enabled but the flux gradient vanishes.

| Equation | Stage | 2 s | 1 s | 0.5 s | 0.25 s | 0.125 s | Min. order |
|---|---|---:|---:|---:|---:|---:|---:|
| C | Euler | 2.55082e-3 | 1.27950e-3 | 6.44408e-4 | 3.22788e-4 | 1.61467e-4 | 0.9895 |
| M | Euler | 1.14181 | 0.572735 | 0.288452 | 0.144487 | 0.0722763 | 0.9895 |
| C | TR | 5.75708e-5 | 1.44788e-5 | 3.62510e-6 | 9.06613e-7 | 2.26674e-7 | 1.9914 |
| M | TR | 0.0257700 | 0.00648106 | 0.00162268 | 0.000405821 | 0.000101465 | 1.9914 |
| C | BDF | 1.38391e-4 | 3.47202e-5 | 8.73707e-6 | 2.18784e-6 | 5.47183e-7 | 1.9906 |
| M | BDF | 0.0619472 | 0.0155416 | 0.00391092 | 0.000979327 | 0.000244932 | 1.9906 |

At 0.125 s the largest absolute relative departures from the predicted
leading terms are 0.01506% for Euler, 0.00311% for TR and 0.01360% for
BDF (rounded up), below the 1% criterion. These comparisons use the
continuous sinusoidal maxima, so the discrepancies include the effect
of sampling at discrete phases.

## Range of the result

The inverse Courant floor constrains the implicit coefficient in
seconds. Independently of the phase sampling, 3.98 MPa ≤ p and
|q| ≤ 140 kg/s put the temporal test's floor between 0.0322748
and 0.0331740 s. The maximum measured floor is 0.0331694 s.
The finest TR-BDF2 coefficient is 0.0366117 s.
The next halving to a 0.0625 s step would violate the TR-BDF2 floor.
Euler could still use that step but would fail at 0.03125 s. These
are fixed stages, without adaptive step doubling.

The 2,080 cell and start-time combinations are independent. There is
no accumulation from an initialized state, Newton iteration, boundary
coupling or propagation through a nonsmooth event. The orders therefore
apply to truncation, independently of any convergence rate in pressure
or flow after time integration. For a separate global pressure comparison
on a linear, frictionless problem, see the
[standing wave](../transient/l6-synthetic.md). Neither experiment is
a comparison with measurements.
