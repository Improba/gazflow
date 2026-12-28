# Does variable duration startup translate to nitrogen?

## Supplementary protocol

The results of the [protocol at 32 traversals](protocole.en.md) and of the [perfect gas test](raffinement-ideal.md) are known. This control is exploratory. Before the calculation, preserve the same law ⌈√N⌉, the four meshes of the perfect gas test, the HEOS table 64 × 128 for nitrogen, and the benchmark at 5.13 MPa without friction over 171 ms. The case at 1 024 resumes the previous experiment's relay; the other three cases differ.

1. Compare the maximum absolute pressure errors on accepted states derived from the included relay, then from 10 ms onward for all tests. Also compare the maxima on the predictors alone. Measure the convergence with mesh refinement and the deviations from the other two options. On the three available meshes, verify the published minima on the stages and final pressure, accurate to 0.01 Pa.
2. On the eleven PT206 to PT216 probes and the five drops from 2 to 20 bar, compare against the solution by similarity without wall. Keep the instants after the latest relay and common to the three computations and the reference. Verify the counts and censoring changes. Evaluate the mean and maximum absolute errors, level by level. Reject a default choice if a single mean increases on the finest mesh relative to the immediate start.
3. Verify the closure of the three balances to 10⁻¹⁰ in relative terms and keep errors at the exact integral. Numerical errors concern a wave with no loss in a real gas. Sensor data provide here only the abscissas and the level selection.

## Incident during the first launch

The first computation stopped before the first step. On the 256-cell mesh, PT216 is located at 61.465 m, beyond the last cell center. Interpolation is therefore impossible. The replay explicitly excludes this single position at this single resolution, without extrapolation. At 171 ms, the reference expansion's front has not yet reached this probe. The other three meshes retain the eleven probes. The rule on the finest mesh remains unchanged.

## Results and decision

**The new rule reduces the startup error, but it fails the passage time criterion.** On the fine mesh, after a drop of 2 bar, the average absolute error over the ten comparable probes decreases from 21.33 to 34.95 µs. The variant remains a research reference. The network engine retains the rejection of breaks.

![Comparison of the three startups. The pressure error decreases across the entire simulation but increases after 10 ms and at the point of a 2 bar drop.](../../../../../../assets/detente-sonique.svg)

### Numerical computation start

A traversal takes Δx₁/c₀. The maximum allowed excludes Heun predictors. It includes the restart state and the final state. The following column pertains only to predictors. Reference pressures are not experimental readings. The [first campaign](README.md) distinguishes the minimum taken over the two stages and the errors at four time points.

<!-- chiffres:heos -->
| Cells | Cell transits | Handover (ms) | Accepted maximum (Pa) | Predictor maximum (Pa) | Accepted maximum from 10 ms (Pa) |
|---:|---:|---:|---:|---:|---:|
| 256 | 0 | 0.000 | 41593.11 | 41811.78 | 591.50 |
| 256 | 32 | 5.555 | 398.67 | 402.07 | 326.46 |
| 256 | 16 | 2.797 | 1248.08 | 1257.73 | 575.27 |
| 512 | 0 | 0.000 | 41757.72 | 41968.62 | 224.13 |
| 512 | 32 | 2.762 | 365.38 | 367.81 | 169.27 |
| 512 | 23 | 1.989 | 654.23 | 659.04 | 151.46 |
| 1024 | 0 | 0.000 | 41838.73 | 42045.59 | 70.52 |
| 1024 | 32 | 1.377 | 359.50 | 361.87 | 62.70 |
| 2048 | 0 | 0.000 | 41879.03 | 42083.81 | 21.38 |
| 2048 | 32 | 0.687 | 356.32 | 358.66 | 26.41 |
| 2048 | 46 | 0.985 | 197.76 | 199.35 | 28.60 |
<!-- fin:heos -->

The two relay rules coincide at 1 024 cells. The square root rule yields 16, 23, 32 and 46 traversed cells. The accepted maximum decreases from 1 248 to 198 Pa. The immediate start remains close to 42 kPa. On the states starting from 10 ms, the maximum decreases for the three refinement variants. At 2 048 cells, the smallest error over this window corresponds to the immediate start. The highest relative residual of the mass, momentum, and energy balances remains below 1.1 × 10⁻¹³.

### Transit time at 2,048 cells

The absolute errors below are those measured from the opening in the simulations, relative to the [reference quadrature](campagne.py). They differ from the relative delays associated with PT201 in the [comparison with experiment](../paroi_reelle/README.md). The PT201 sensor is excluded here. The head position may depend on the initial guess at this first sensor.

<!-- chiffres:passagesheos -->
| Pressure drop (bar) | Crossings | Immediate (µs) | 32 cell transits (µs) | 46 cell transits (µs) |
|---:|---:|---:|---:|---:|
| 2 | 10 | 21.332 | 31.154 | 34.949 |
| 5 | 10 | 12.440 | 14.404 | 11.450 |
| 10 | 9 | 3.162 | 1.935 | 0.660 |
| 15 | 9 | 1.843 | 0.016 | 0.019 |
| 20 | 8 | 8.561 | 0.017 | 0.009 |
<!-- fin:passagesheos -->

The three calculations and the reference yield the same transit times before the end of the interval for the treated positions. The common count after the last relay is 43 on the 256-cell mesh and 46 on each of the three other meshes. The variant with 46 traversals improves the averages at 5, 10, 15, and 20 bar, without compensating for the overshoot at 2 bar in the decision rule. The values below the microsecond represent agreement between calculations. They do not reflect sensor precision.

## Reproduction

From this folder, in the [benchmark environment](README.md#perimeter-and-replay), the [reader](raffinement_heos.py) reuses the [independent reference](campagne.py) and checks six trajectories against the report from the first campaign. The [complete report](raffinement-heos.json) includes temporal maxima, balances, and mean and maximum errors per level.

```sh
python3 -B raffinement_heos.py > heos-rejoue.json
cmp raffinement-heos.json heos-rejoue.json
```
