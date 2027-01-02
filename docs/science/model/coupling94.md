# Stage coupling at nearly equal density (94)

## Hypotheses and criteria fixed before calculation

This protocol tests the [predicted coupling](06a-transient-quality-coupling.md#predict-composition)
of L7b and L8b. It distinguishes a defect in the stage gas from a failure
to conserve the accepted inventory. Evidence here is analytical and
numerical, without measurements or independent network software.

The stopping indicator is the maximum over pipe points of
`|δq| τ / m × (max(M/T) / min(M/T) − 1)`. The mass scale is the smaller
adjacent predicted cell stock. The contrast is local except at a new inlet.
This is a displacement estimate. It is blind to equal molar masses and
to compensating temperature and composition changes. The small correction
can also shift parcel masses at an end without recomputing the incoming
mixture after reversal. Neither a small indicator nor exact conservation
implies a small defect in each stage field.

**Independent construction.** Use a horizontal, single-cell pipe (100 m,
diameter 0.6 m), constant Darcy factor 0.02, methane at 300 K, steady inlet
pressure 3 MPa, initial through-flow 4 kg/s. Use ideal gas with
`R = Rᵤ/M`, constant `cp = 5000 J/(kg K)`, adiabatic walls and relaxed storage.
Close the first port and reverse the second to inject 4 kg/s. Take an
implicit Euler step of 10 s. The recipe is 10 mol % hydrogen in methane.
For initial and injected molar masses `M₀, Mᵢ`, choose
`Tᵢ = T₀ Mᵢ/M₀`, and repeat with a relative perturbation of +10⁻⁸.
For a control, retain pure methane at the initial temperature.

The initial flow guess introduces only methane. With realized mass input
`b = 40 kg` and initial mass `m = V p̄₀ M₀/(Rᵤ T₀)`, advection before
storage work instead gives

- `x_H₂ = 0.1 (b/Mᵢ) / (m/M₀ + b/Mᵢ)`,
- `T = (m T₀ + b Tᵢ)/(m + b)` and `h = cp T`,
- `M = (m + b)/(m/M₀ + b/Mᵢ)` and `ρ/ρ₀ = (M/T)/(M₀/T₀)` at fixed pressure.

Even for exact compensation, mass and mole weights differ. With
`w = b/(m+b)` and `r = Mᵢ/M₀`, the ratio of original to mixed density is
`1 + w(1−w)(r + 1/r − 2)`. Thus equal inlet densities can still
give a nonzero cell density defect at second order in the contrast.

**Decisions.** Compare the gas used for hydraulics to a fresh prediction
from the accepted state with the realized span-mean flows. Evaluate
density at the same solved pressures before storage offsets. Check each
absolute mole fraction difference, temperature in K, specific enthalpy in
J/kg and density relative to the replay. Require agreement with the
construction to 10⁻¹⁰ in mole fraction and relative density, 10⁻⁷ K and
10⁻³ J/kg. The hypothesis is a false negative at the existing 10⁻⁵
indicator threshold, with a hydrogen defect above 10⁻³ and a temperature
defect above 0.1 K. Retain the counterexample even if a correction is added.
A homogeneous control must give zero within those numerical tolerances.

Reconstruct each constituent inventory from the parcels and
`U = Σ mⱼ cp Tⱼ − V p̄` independently of the reported balance. Check
increments against injected moles and `b cp Tᵢ` on each Euler step,
including a second step after serialization and restart, to 10⁻¹⁰ of
the corresponding inventory or exchange scale. Check the existing
energy balance and compare observed and unobserved solves for identical
accepted results. Exercise both stages of TR-BDF2 separately. A fresh
mean-flow prediction is a diagnostic of the stage model only. Ordered
transport after acceptance can differ, especially at a reversal. No
physical validation or time-discretization error bound follows.

## Additional reversal control

Keep the same Euler experiment and set `Tᵢ = 285 K` for the 10 mol %
hydrogen blend. This distinguishes failure of the initial stopping test
from failure of the shortcut after correction. The nominal indicator
`(80 kg / m) × (Tᵢ M₀ / (T₀ Mᵢ) − 1)` lies between 10⁻⁵ and 0.02.
The code should correct the flow once. Merely extending the outlet
parcel during this reversal would retain methane despite the new recipe.
Test that hypothesis with the same analytical residuals, thresholds and
restart checks. Count reversed ports between the *last* prediction and
the replay, so this count can be zero after correction even though the
boundary reversed.

## Candidate replay rule and independent scales

A pressure and flow solve with the predicted gas defines a map to
realized mean flows. One fresh advection from the accepted origin at
those flows gives a second gas field. Their difference measures the
fixed-point residual of that mean-flow model in the pipe cells.

Keep the production algorithm as the default. Compare an observational
replay and a separately enabled correction on the same four controls.
Whenever the original stopping indicator is satisfied, the correction
requires all of the following maxima to pass.

- Require relative density residual at most 10⁻⁵, using the existing
  density scale now applied directly to the EOS residual.
- Require the absolute residual of each mole fraction to be at most
  10⁻⁵ (10 ppm molar). This is an independent engineering scale for
  the experiment. No density estimate implies this accuracy.
- Require the temperature residual in K to stay within the configured
  absolute temperature scale of the time step controller (0.001 K by
  default), independently of the relative controller term.

Record the absolute specific enthalpy residual separately. An arbitrary
additive enthalpy datum would change a relative enthalpy test. Use the
existing energy checks on accepted transport. The criteria are local
numerical controls, without a custody-transfer or safety interpretation.

On failure of a field test, replace the prediction by the fresh replay,
clear secant history and solve the stage again. Continue to require the
original stopping condition. Keep the existing limit of thirty total
corrections, counting both kinds. An unavailable replay is diagnostic
in observation mode and must fail closed in correction mode.

For prescribed endpoint flows and one cell the fresh gas is independent
of the next pressure iterate under these ideal, adiabatic assumptions.
Expect one additional solve in each nonuniform Euler control and none for
the homogeneous control. Require the field criteria, the independent
balances and restart agreement above. Check identical serialized results
with observation and without it. Preserve an explicit rejection when
the correction budget is exhausted. Record the mode in the diagnostics.
