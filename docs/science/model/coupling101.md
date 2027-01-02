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

## Use with an accepted state

Call [`stepper.ideal_pressure_defects_pa(&state)`](../../../back/crates/gazflow-core/src/transient/study/coupling_audit.rs)
on a state from the same study. Each entry is D in Pa for one pipe.
A positive value means the hydraulic mean exceeds the value from
the parcels. The method sums both endpoint pressures of every
equal-length cell with half weights and uses the pipe volume from
the network. It honors a fixed specific gas constant if configured.
It requires ideal gas with thermal parcels in molecular components.
A source mixture represented by global properties, an unsupported
EOS or a missing profile returns an error. The caller must supply
the matching network and gas model.

This optional calculation traverses the pressure points and parcels
once, with compensated sums. It requires no additional hydraulic
solve, leaves replay policy untouched and adds no restart data.
Opposite local defects can cancel in a pipe mean. The
[test](../../../back/crates/gazflow-core/tests/transient_coupling_audit.rs)
also includes arithmetical checks with a fabricated middle pressure
and a changed specific constant, separate from the filling runs.

## Additional interpretation of the two pressure scales

A limiting calculation for **complete mixing** helps interpret the
predeclared segregated comparison. With Rmean = (m₀R₀ + bRᵢ)/(m₀ + b),
the same prescribed U gives Pmix = U / [V (cp/Rmean − 1)]. For
conserved energy and mass of both gases, the two checks are related by

`Pbox − Pmix = (D + C) / (1 − Rmean/cp)`.

This follows by expanding the parcel product and using
Σ mⱼ cp Tⱼ = U + VPbox. The mixed and segregated predictions coincide
for methane. With P₀ = 2,999,991.356 Pa from the earlier control and
40 kg injected, they differ by amounts comparable to the test margin.

| Inlet | Segregated rise (Pa) | Mixed minus segregated (Pa) |
|---|---:|---:|
| Methane, 300 K | 245,401.51 | 0.00 |
| Blend, equal density | 245,496.39 | +2,007.78 |
| Blend, 285 K | 255,570.68 | +1,187.01 |
| Blend, 315 K | 282,484.14 | −1,006.97 |

Both calculations use prescribed inputs alone after initialization.
They represent different physical assumptions. They do not establish
upper and lower bounds on a real transient.

For the numerical check, reconstruct both sides after every step.
Use the same 0.00001 Pa arithmetic tolerance on
`(Pbox − Pmix) (1 − Rmean/cp) − D − C`. The two expressions use
different forms of the same balances, so this check does not supply
another independent physical reference.

## Reproduction

Run in the [development container](../../architecture/overview.md#development-workflow)
from the Rust workspace.

```sh
cargo test --locked -p gazflow-core --test transient_coupling_audit -- --nocapture --test-threads=1
```

Read the lines starting with `fill Tin`. The fields `ref`, `D`, `C`
and `E` give the segregated absolute pressure, parcel discrepancy,
covariance and discrepancy from the segregated reference at 10 s,
in Pa. The pair `peaks` gives the largest sampled absolute D and E
for that run. The remaining fields report factorizations, maximum
inverse CFL floor in seconds and maximum absolute energy discrepancy
in J from the independent parcel inventory.

## Results of 2 January 2027

All 56 trajectories completed under the protocol at `df4a4e09`.
The checks of mass, linepack, constituent moles, internal energy,
thermal ledger and pressure identities passed on all 1,016 steps,
including the steps after 48 restarts. The largest reconstructed
energy discrepancy was about 8.34 × 10⁻⁷ J. The largest reported
inverse CFL floor was 0.120051 s against a minimum step of 0.15625 s.
Another halving would cross the floor. Each mode used 52 numerical
factorizations in total. This count excludes the effort of replay
and additional solves with reused factors.

Signed discrepancies at 10 s are in Pa. The last column gives the
largest sampled absolute discrepancies across all seven grids, in
the order D and E. Values are rounded independently.

| Inlet | Mode | D, 1 step | E, 1 step | D, 64 steps | E, 64 steps | Peak magnitudes D / E |
|---|---|---:|---:|---:|---:|---:|
| Methane | Off | +863.63 | +963.50 | +0.21 | +0.23 | 863.63 / 963.50 |
| Methane | Correct | +863.63 | +963.50 | +0.21 | +0.23 | 863.63 / 963.50 |
| Equal density | Off | +780.06 | +868.62 | +1,798.99 | +2,008.02 | 2,022.83 / 2,257.64 |
| Equal density | Correct | +2,684.11 | +2,993.66 | +1,798.99 | +2,008.02 | 2,684.11 / 2,993.66 |
| 285 K | Off | −8,243.03 | −9,205.67 | +1,067.03 | +1,187.27 | 8,243.03 / 9,205.67 |
| 285 K | Correct | +2,016.62 | +2,244.77 | +1,067.03 | +1,187.27 | 2,016.62 / 2,244.77 |
| 315 K | Off | +243.48 | +253.91 | −888.30 | −1,006.67 | 16,360.54 / 18,260.49 |
| 315 K | Correct | +243.48 | +253.91 | −888.29 | −1,006.67 | 888.29 / 1,006.67 |

Both methane discrepancies decreased at every halving. **None of
the three blends passed both 1 kPa checks on the finest grid.**
The pressure departures from segregated filling represent 0.82%,
0.46% and 0.36% of the respective rises. Only the hot blend passed
the parcel check. Its segregated discrepancy exceeds the screen
by just 6.67 Pa, insufficient evidence of an actual limit violation
given the physical assumptions and unknown measurement uncertainty.

The single-step improvement hypothesis held only at 285 K. Correct
increased both discrepancies at equal density and left them unchanged
at 315 K. This does not vindicate the original equal-density prediction.
It misses hydrogen on that step, as shown in [94](coupling94.md).
At 315 K with two steps, Off had a peak absolute E of 18,260.49 Pa
at 5 s yet ended within 606.37 Pa at 10 s. Correct reduced this
peak to 692.40 Pa. A margin decision using only the final pressure
would miss the intermediate disagreement.

At 64 steps, C with Correct was −1,798.77, −1,066.80 and +888.57 Pa
for the three blends. D + C stayed below 0.28 Pa in magnitude. With
either mode the final pressure was within 0.31 Pa of complete mixing.
The final E changed by less than 1 Pa from 32 to 64 steps for each
blend and mode. This is consistent with the product of means in a
single hydraulic cell spanning a segregated front. Time refinement
alone cannot recover the missing covariance on these grids.

Keep the existing defaults. Use replay to investigate stage errors
and the parcel diagnostic to flag accepted pressure inconsistencies.
Before adopting a different storage law, test the effect of spatially
resolving the front and of distributing compression work between
gases on independent geometries. No experimental or industrial
qualification follows from this one-cell comparison.
