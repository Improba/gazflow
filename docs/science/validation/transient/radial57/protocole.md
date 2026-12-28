# S4 · Numerical test fixed prior to computation

The objective is to measure the error due to conduction alone after a temperature ramp. No measurement, no adjustment on this test. The thresholds of this reference case apply only to this brick and this stage.

## Conditions per meter

Solids and gas at 285 K; the distant field is maintained at 285 K over a cylinder of radius 1.5 m. The gas is raised to 305 K at 0⁺ and remains imposed thereafter. Internal radius 0.300 m, film coefficient 8 W/(m² K). The geometry and base properties are inspired by [case C03](../c03/README.md). The coating, contacts, and distant radius are specific to this reference case.

| Layer | External radius in meters | Conductivity in W/(m K) | Capacity in J/(m³ K) | External face contact in m² K/W |
| --- | ---: | ---: | ---: | ---: |
| Steel | 0.312 | 45 | 3 600 000 | 0.001 |
| Coating | 0.316 | 0.4 | 1 500 000 | 0.003 |
| Soil | 1.500 | 1.6 | 2 100 000 | 0 |

## Reference and controls

- Independent Laplace transform calculation, radial integration using RK4 followed by contour quadrature. Compare with 1 h, 1 d, 7 d, and 30 d the instantaneous flows and accumulated energies on the gas side and the far field side. Check separately the radial and contour components. Require discrepancies below 0.0001 W/m and 0.000001 in energy entry at the same date. Also verify the inversion of a known step and a known ramp.
- Finite volume conduction. Use base steps of 30, 300, 1 800 and 3 600 s respectively over the intervals ending at the four times. At one quarter of those step sizes, test 1/1/1 (coarse reference), 1/1/16 (reduced), 2/2/32, 4/4/64 and 8/8/128 annular layers (wall/coating/soil). On the 8/8/128 grid, also test the base steps and half steps. Report discrepancies even in case of failure. Do not require strict decrease when spatial and temporal errors offset each other.
- For each date, report the two absolute flow deviations from the gas reference flow and the two absolute energy deviations from the reference energy input. These denominators remain positive, even when the far field has received almost nothing. Targets on the worst of the sixteen normalized deviations at fine steps: 3% for reduced and 0.5% for 8/8/128. Also verify the material balances at each step and the sum against stored temperatures at the four dates.
- Check separately uniform rest, sign and symmetry of transfer, exact steady-state resistance, restart after serialization, rejection of an incompatible history and invalid or out-of-budget data. Preserve the coarse counterexample.
- In sensitivity, separately shift the film by ±20%, soil conductivity, then both contact resistances together. Keep the 8/8/128 mesh and one-quarter time step. The bounds are illustrative, without probability density or claim of representativeness of a site.
