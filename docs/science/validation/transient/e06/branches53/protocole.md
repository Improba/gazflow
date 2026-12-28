# R21 · Does the local flow rate explain thermal delays?

The protocol from December 22, 2026, was fixed prior to the variable coefficient calculations. The [readings](../branches50/lectures.csv), the [results at fixed h](../branches50/thermique.md), and the [sensitivity to contraction](../branches51/README.md) are known.

## A single physical change

Keep the [reference benchmark](../branches50/methode.md), in particular Cc = 0.80, Darcy = 0.03, perfect air at 591 kPa and 288 K, with instantaneous opening. Keep the [wall maintained at 288 K and its local integration](../branches50/thermique.md). Replace uniform h by h = k Nu / D in each cell at each step, after braking. No adjustments based on dates. Measurements are not input data for the benchmark.

- [Munkejord et al., preprint of 2021, § 3.2.3, p. 14, equations 10, 12 and 13](https://www.pvv.org/~stm/dring/depress-mix-exp.pdf#page=14). Use only the single-phase internal correlation. For Re = |ρu| D / μ, Nu = 3.66 up to 2 300, then linear interpolation up to the Dittus-Boelter value at 3 000. From 3 000, Nu = 0.023 Re^0.8 Pr^b, with b = 0.4 if T ≤ 288 K, 0.3 otherwise.
- [Table A-9, air at 15 °C and 1 atm](https://www.me.psu.edu/cimbala/me433/Links/Table_A_9_CC_Properties_of_Air.pdf#page=1). Fix μ = 1.802 × 10⁻⁵ Pa s and k = 0.02476 W/(m K) near the initial state. Recalculate Pr = μ cp / k with cp = 1 004.5 J/(kg K) from the benchmark.
- [Typical turbulent domain, BYU, § 8.5](https://www.et.byu.edu/~vps/ME340/TABLES/8.5.pdf#page=1). At each time step, distinguish the contributions to the sum of heat fluxes in absolute value for Re < 2 300, 2 300 below 3 000, 3 000 below 10 000 (turbulent extrapolation), and at least 10 000. Separate trunk and set of branches. Preserve the maximum values of Re and h and the signed heat fluxes for the balances. These diagnostics neither confirm a steady-state flow nor establish an applicable correlation at the front.

## Unchanged criteria

Apply the [initial protocol](../branches50/protocole.md) to the 36 cases. Compare separately the 12 dates at point 6 and the 12 spatial dates, the 9 small-orifice dates, and the 15 others. Count agreements within ±0.20 s on the fine grid, missing passages (failures), absolute errors relative to adiabatic conditions at Cc = 0.80, discrepancies between successive grids, any overshoot exceeding 0.05 s on the last pair, and any change in decision. Also check the four differences at point 6 between 5.5 m branches and the reference case within ±0.40 s. Correction is valid only if all dates and differences are within ranges and all numerical checks pass.

Reject any state outside the benchmark domain or any CFL value exceeding 0.5. Require that the residual magnitudes of mass and total energy be equal to or less than 10⁻⁹ for the entire network and for each branch, with signed heat subtracted from the final inventory augmented by rejection. Retain discrepancies. Keep business rejection R21 in all cases.
