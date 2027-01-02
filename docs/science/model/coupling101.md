# Pressure closure across a thermal composition front (101)

## Protocol fixed before calculation

Extend the [one-cell reversal](coupling94.md) without changing the model,
stopping conditions or defaults. Can a converged stage and a closed
energy ledger resolve a pressure margin of 1 kPa (10 mbar) at 10 s?
This synthetic resolution is about 0.4% of the analytical 245.4 kPa
methane rise. It lies below the 2.13 to 11.45 kPa single-step changes
already observed with replay. No operating limit or instrument
uncertainty is available.

Keep the rigid, horizontal, adiabatic 100 m by 0.6 m cell at 3 MPa
inlet pressure, initially carrying 4 kg/s of methane at 300 K.
Close the first port and inject 4 kg/s at the second. Use ideal gas,
constant cp = 5,000 J/(kg K), Darcy factor 0.02 and relaxed storage.
Test methane at 300 K and 10 mol % hydrogen in methane at three
temperatures. Use the equal-density temperature (about 273.77 K),
285 K and a new 315 K control to reverse the temperature contrast.
These are development controls on one network.

### Two distinct checks

1. **Accepted state.** The ideal gas law integrated over material
   gives the volume mean pressure Pq = Σ mⱼ Rⱼ Tⱼ / V with each
   Rⱼ = Rᵤ/Mⱼ. Measure the signed defect D = Pbox − Pq using the
   trapezoidal volume mean of hydraulic pressures. This identity
   needs no uniform temperature or pressure. It uses simulated
   parcels, so it tests consistency only. A cell average that uses
   the product of mass-mean R and mass-mean T omits their mass
   covariance. Measure C = Σ mⱼ (Rⱼ − Rmean) (Tⱼ − Tmean) / V.
   A homogeneous product closure would leave D near −C.
2. **Prescribed input.** Construct a separate slow-filling reference
   with common pressure, no heat or species exchange across the
   front and reversible adiabatic compression of the original
   methane. Neglect kinetic energy and gradients. Let P₀ be the
   initial box mean, m₀ = VP₀/(R₀T₀), b the injected mass, Rᵢ the
   inlet specific constant, and U = m₀ cp T₀ − VP₀ + b cp Tᵢ.
   The original gas has temperature T₀ (P/P₀)^(R₀/cp). Eliminate
   the injected gas temperature integral between U and PV to obtain

   `U = (cp/Rᵢ − 1) VP + cp (1 − R₀/Rᵢ) m₀ T₀ (P/P₀)^(R₀/cp)`.

   The right side increases for R₀ ≤ Rᵢ < cp. Bisect between P₀
   and 2P₀ after checking the bracket. Methane recovers the exact
   [filling rise](coupling94.md#independent-pressure-check-for-pure-methane).
   For the blends this is a limiting model. Waves, friction in
   momentum and the distribution of pressure work across the front
   can all cause departures. Report Pbox − P separately from D.

### Runs and decisions

Use predicted implicit Euler, replay Off and Correct, with 1, 2, 4,
8, 16, 32 and 64 equal steps to 10 s. Retain all failures. Check
the actual inverse CFL floor at each step. Restart from serialized
state halfway through each even count and reapply replay mode.
Check every accepted step against prescribed increment balances
for mass, each constituent and internal energy, retaining the
[existing tolerances](coupling94.md). Compare D against a direct
binary-mixture reconstruction to 0.00001 Pa (about 3 parts in
10¹² of initial pressure, a numerical cross-check). Exercise
missing data rejection. Count numerical factorizations as a proxy
for work.

Expect the homogeneous errors to decrease with refinement. Test
whether for each blend both absolute final discrepancies fall
below 1 kPa at the finest step, and whether Correct reduces each
single-step discrepancy. Record failures of these hypotheses,
including any discrepancy that persists under refinement. A small
final defect cannot rule out a larger intermediate one, so retain
peak sampled magnitudes as well. This diagnostic study changes
no solver decision and makes no claim of transfer to other networks.
