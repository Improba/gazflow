# Experimental delays and missing data

## Comparison on a network with twenty tees

**A common clock offset cannot reconcile the nine delays at the small orifice.** Across all four variants of the standalone E06 benchmark, the discrepancies at this opening persist when the grid changes and when the reading marks shift by one pixel.

This study reanalyzes the [air blowdown measurements by Hasegawa, Kawaguchi and Tanaka](https://doi.org/10.1299/kikaib.54.1602) in Figures 7 and 8. These measurements were already used to assess [branching](../e06/branches50/README.md), [heat transfer](../e06/branches50/thermique.md) and [contraction](../e06/branches51/README.md). The reference is the time required for pressure to drop by 17% of its initial value. The [reading method](../e06/branches50/methode.md) yields 24 times on a 443.2 m pipe with or without lateral branches. The E06 benchmark uses its own compressible Euler solver. This exploratory check provides neither a new experiment held out for validation nor a direct comparison of GazFlow with measurements.

The [verification script](laboratoire.py) reuses the traces in the repository and checks their balances. For each delay, it compares simulations on 440 and 880 cells with the central reading and readings one pixel above and below it. The reading band remains ±0.20 s. Agreement requires all six residuals to lie within this band. An early or late classification requires all six to lie outside the band on the same side. All other cases are classified as sensitive. This sensitivity test does not quantify statistical uncertainty.

| Standalone calculation | Agreement | Early | Late | Sensitive |
|---|---:|---:|---:|---:|
| Adiabatic, Cc = 0.80 | 12 | 10 | 0 | 2 |
| h = 25 W/(m² K), Cc = 0.80 | 0 | 0 | 23 | 1 |
| h = 100 W/(m² K), Cc = 0.80 | 0 | 0 | 24 | 0 |
| Adiabatic, Cc = 0.62 | 12 | 0 | 11 | 1 |

At the smallest opening, N = 0.07, all nine crossings are early in the first variant and late in each of the other three. To test for a common shift d in the time origin, consider the nine residuals e = fine-grid result − central reading. Each measurement requires −0.20 − e ≤ d ≤ 0.20 − e. The intersection is empty in every variant. In the first, the constraints would require both d ≥ 1.027 s and d ≤ 0.671 s, subject to rounding. The test cannot distinguish other possible causes, including opening kinematics, wall heat transfer and the discharge law.

## Targeted search for synchronized time series

The sources reviewed on 28 December 2026 leave comparison with an instrumented gas transmission network open.

| Source reviewed | Relevant data | Limitations for accepting or rejecting a calculation |
|---|---|---|
| [Study of an operating transmission pipeline](https://www.mdpi.com/2311-5521/8/2/45) | Two-line schematic over 176.9 km and pressure measurements every minute for five to ten days. | The authors state that measured temperatures were not processed. No complete synchronized series of flows and controls was identified in the publication. |
| [Compressor shutdown, PSIG](https://www.atmosi.com/media/1389/modelling-of-rapid-transients-in-natural-gas-pipelines.pdf) | Pressure sampled every 0.1 s at the automatic valve. | Boundary values at 10 s intervals were interpolated for the calculation. No complete raw dataset was identified for independent replay with timestamped controls. |
| [PE leak-tightness tests, Zenodo](https://zenodo.org/records/20582921) | Pressure drop, ambient temperature and gas temperature over 900 s. | The channel list provides neither synchronized flows nor compressor controls. |
| [Deltares, filling and draining](https://pmc.ncbi.nlm.nih.gov/articles/PMC11161508/), [data](https://doi.org/10.57760/sciencedb.13651) | Simultaneous pressure, flow and temperature measurements with a description of the setup. | Two-phase water and air flow lies outside the single-phase gas transport model. |

For the next eligible dataset, reserve a complete sequence of operations before tuning, including response delays and wave returns. Retain native timestamps, sensor positions and their uncertainties. Distinguish boundary conditions from internal measurements used to assess the trajectory. The analytical reference cases and laboratory readings above do not establish industrial parity.
