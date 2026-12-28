# Engine protocol before calculation

The reading of the [two oscillograms](../methode.md) is known. Compare the two configurations with GazFlow without modifying the model based on the differences. No physical acceptance threshold.

- Trunk and branch 3 of length L = 0.15 m. Branch 2 of length mL for m = 1 and 2. Diameter 0.005 m. Zero flows at the ends, internal junction without loss. Balance at 101 325 + 980.665 Pa absolute, then imposed pressure of 101 325 Pa from the first stage. The −100 mmCE step is conditional and its actual duration is unknown.
- Same ideal gas isothermal substitution on both networks. T = 293.15 K and R = 343²/T to impose c_T = 343 m/s, independently of the molar mass. Inertial, without convective term, without friction or thermal effects. No wall correction. TR-BDF2, N = 8, 16, 32 cells per L and Δt = 2L/(343 N), horizon 56L/343. In case of termination, preserve the diagnosis and do not complete the signals.
- Monitor the maximum of |u|/343 at the accepted points and the accumulated mass deviation relative to the initial inventory. Compare each end to the following grid at common instants by averaging the absolute pressure differences.
- Identify the extrema of the raw pressures at the two ends, over three cycles around the peaks at nT and the troughs at (n+½)T, within a window of ±T/4. T is the [fundamental period without losses](../fonds.py). To recover the three last readable troughs from Figure 9, assume n = 2, 3, 4 on I and n = 1, 2, 3 on II, based on the number of visible oscillations. The temporal origin is not given. Check sensitivity by advancing the cycle selection. Flag boundary extrema. No re-alignment of calculated pressures.
- Reuse the same average period, the three peak-to-trough excursions, and the ratio of the third to the first one as observed in the measurements. Retain convergence failures or discrepancies, including if a coarse mesh better mimics the measured decay.

## Exploratory complement with friction

After reviewing the six lossless calculations, replay the same cases by reactivating the default Darcy friction and prescribing μ = 15 × 10⁻⁶ × 101325 / 343² Pa·s. This dynamic viscosity ensures a reference kinematic viscosity identical to that of the [acoustic reference case](../methode.md) at ambient pressure. Maintain the same windows, balances, and grid comparisons. Temperature remains fixed and the Darcy law is quasi-steady state. No adjustments are made to the oscillograms.
