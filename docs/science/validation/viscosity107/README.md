# Capillary viscosity of a hydrogen-rich methane blend

GazFlow evaluated 36 laboratory states from Betken et al. (2024) with GERG-2008 mass density and the existing Lennard-Jones viscosity model. The uncertainty comparison follows the [frozen protocol](protocol.md) and uses the published expanded combined uncertainty (`k = 2`) of each experimental viscosity. [Source measurements](measurements.csv) · [Per-point results](results.json)

| Composition | Within expanded uncertainty | Mean signed error, µPa·s | Mean signed error | Mean absolute relative error | Largest absolute viscosity error | Largest absolute error relative to uncertainty |
|---|---:|---:|---:|---:|---|---|
| 89.6111 mol% H₂, balance CH₄ | 13/18 | +0.1292 | +1.203% | 1.203% | +0.2241 µPa·s (+2.058%), `t12-12` | +1.438 × Uc, `t12-10` |
| Pure H₂ control | 0/18 | −0.3804 | −4.010% | 4.010% | −0.5099 µPa·s (−5.133%), `t10-14` | −7.163 × Uc, `t10-01` |

The mixture predictions exceed the measured values at all 18 states. The five uncertainty exceedances (`t12-03`, `t12-04`, `t12-09`, `t12-10`, `t12-16`) span the three isotherms and occur at 7.53704 to 10.0855 MPa absolute. The `t12-09` residual is +0.1213 µPa·s against a reported uncertainty of 0.12 µPa·s, so this classification is close to the printed boundary. Pure hydrogen predictions are below the measurements at all 18 states, with errors from −5.133% to −2.335%. The least pronounced uncertainty exceedance in that control is `t10-13` (−0.2248 µPa·s against 0.22 µPa·s).

At fixed density, velocity and diameter, the largest relative viscosity errors in the two cohorts correspond to a 2.02% lower Reynolds number for the mixture and a 5.41% higher Reynolds number for the pure hydrogen control. These sensitivities isolate viscosity. The experiment covers three near-ambient and warmer isotherms (about 298, 323 and 348 K), 2.94 to 15.01 MPa for the mixture and 2.96 to 18.42 MPa for the control. It provides laboratory property evidence at those points. Friction, network operation and the trace-hydrogen transition require separate evidence. The [Owuna comparison](../cases/viscosity-owuna/README.md) uses different states and includes correlation dispersion in its agreement threshold.

## Replay

Run the [integration test](../../../../back/crates/gazflow-core/tests/viscosity107.rs) in the repository's Docker environment from `back/`.

```bash
cargo test -p gazflow-core --test viscosity107 viscosity107_measured_capillary_comparison -- --nocapture
```

The test embeds the CSV and emits a JSON record marked `VISCOSITY107`, with the input SHA-256, 36 scored rows and cohort summaries. This test passes when all measurements are processed and all predictions are valid, including cases with a reported uncertainty exceedance. The archived replay completed with one test passed. The reported counts and summary statistics were independently recomputed from the emitted row values and the frozen CSV.

## How much of that bias can reach friction?

As a separate sensitivity calculation after the comparison, set a
reference Reynolds number with each measured viscosity. At fixed mass
flow, density and diameter, multiply that number by measured viscosity
divided by calculated viscosity. Solve the same turbulent Colebrook
equation at both Reynolds numbers. For the Darcy pressure gradient at
fixed state the relative change equals that of the friction factor.
The [offline calculation](sensitivity.py) uses bisection independently
of the solver's Newton iteration. Run it with Python 3 from this folder.

| Reference Reynolds number | Relative roughness | Worst change, blend | Worst change, H₂ |
|---:|---:|---:|---:|
| 100,000 | 0 | +0.426% | −1.091% |
| 100,000 | 0.0001 | +0.382% | −0.975% |
| 100,000 | 0.001 | +0.194% | −0.490% |
| 1,000,000 | 0 | +0.350% | −0.897% |
| 1,000,000 | 0.0001 | +0.176% | −0.444% |
| 1,000,000 | 0.001 | +0.031% | −0.077% |

For scale, 1.091% of a 1 bar friction loss is 10.91 mbar. In fully
developed laminar flow the friction loss instead scales directly with
viscosity. The reference flows and roughness values illustrate different
sensitivities. The capillary experiment did not measure these pipe losses.
Do not apply a constant bias adjustment to a network, especially across
compositions where the observed sign changes.
