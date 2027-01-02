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

## Results of 2 January 2027

The [Euler reversal test](../../../back/crates/gazflow-core/tests/transient_coupling_audit.rs)
reproduced both failure mechanisms. The values in the table are the first
candidate that meets the production stopping condition. Differences are
absolute maxima against a fresh replay. The pressure column reports the
change in mean pressure at 10 s when enabling correction.

| Injection | Indicator | Δx H₂ | ΔT (K) | Δh (J/kg) | Relative Δρ | Change in mean pressure (Pa) |
|---|---:|---:|---:|---:|---:|---:|
| Methane, 300 K | 0 | 0 | 0 | 0 | 0 | 0 |
| Blend, 273.76977097 K | 3.26 × 10⁻¹⁷ | 0.00743712 | 1.791861 | 8,959.30 | 0.000533175 | +2,125.04 |
| Blend, relative perturbation +10⁻⁸ | 1.47 × 10⁻⁹ | 0.00743712 | 1.791861 | 8,959.30 | 0.000533176 | +2,125.05 |
| Blend, 285 K | 0 | 0.00743712 | 1.024692 | 5,123.46 | 0.00310714 | +11,450.44 |

The uncorrected pressure was 3,246,356.36 Pa in all four cases. The
first two blends stopped immediately. At 285 K the end-mass adjustment
matched the new flow after one iteration but retained methane. The
analytical cell checks passed in each case. The experimental correction
used one additional hydraulic solve for each blend and none for methane.
After correction all four measured field residuals were zero on the
first step. The pressure changes measure sensitivity to the stage gas.
The reversal test alone supplies no independent pressure reference.
The [separate filling check](#independent-pressure-check-for-pure-methane)
below covers the pure methane control.

The reconstructed constituent and mass increments passed on both steps,
including after restart. The largest absolute error in reconstructed
internal energy change was 3.06 × 10⁻⁷ J or less. The existing thermal
ledger checks also passed. The two-stage test checked the two replay
spans on a homogeneous reversal, then verified that lagged coupling
cleared the diagnostics. Separate unit checks exercise the unavailable
replay and the shared correction budget at the decision level.

The first restart comparison mixed a newly created stepper with one
retaining its factors. On the second homogeneous step they took seven
and ten Newton iterations respectively. Their mean pressures differed
by 4.49 × 10⁻⁷ Pa. This comparison cannot isolate the effect of observation.
With matching fresh steppers, the complete serialized solution after
state round-trip in audit mode was byte-identical to the unobserved one
on each step. The analogous comparison with correction enabled on both
sides was also byte-identical. Keeping the separate warm trajectory
gave at most 4.50 × 10⁻⁷ Pa difference in mean pressure across the tests.

## Use and interpretation

The [Rust stepper](../../../back/crates/gazflow-core/src/transient/study/coupling_audit.rs)
defaults to `CouplingReplay::Off`. For direct `euler` or `tr_bdf2` calls
with predicted transport, select `CouplingReplay::Audit` or explicitly
opt into `CouplingReplay::Correct` with `set_coupling_replay`. Inspect
`coupling_audit()` before the next call. It records each candidate,
including the selected mode, elapsed span, correction count, stopping
indicator, absolute temperature limit and residuals or replay error.
A repeated span denotes another attempt. The mode is local to the
stepper. Record it separately and reapply it on restart. The model stamp,
scheduled solver and HTTP API remain unchanged.

Each replay requires another parcel advance and evaluation of both gas
fields at both ends of each pipe cell. The maxima exclude nodes and
algebraic elements. The reversal count compares strict flow signs in
the last prediction and the replay, without a zero-flow dead band.
The check concerns the stage field before storage offsets. It cannot
certify fuel, wall temperatures, pressure work or the ordered quadrature
used for accepted transport. In particular, two opposite signed transfers
can cancel in a span average while exchanging different constituents.
No conclusion on network convergence, experimental accuracy or industrial
qualification follows from this control.

## Independent pressure check for pure methane

### Protocol fixed before the refinement runs

The published single-step methane result above motivated this check.
Keep the same horizontal, rigid, adiabatic 100 m cell and constant
`cp`. Retain Darcy friction in momentum and neglect kinetic energy
in the low-Mach energy balance. With pure methane throughout,
`Rs = Rᵤ/M₀` is constant. Integrating `ρ u = (cp/Rs − 1) p` over the
volume gives `U = (cp/Rs − 1) V p̄`, even for nonuniform temperature.
Use the box average of the two end pressures to approximate the volume
mean. Measure its rise from the initial state. The prescribed 40 kg
injection gives an independent [adiabatic filling](../validation/transient/couplage56/README.md)
reference at 10 s of `Δp̄ = 40 cp T₀ / [V (cp/Rs − 1)]`.
This identity gives no pressure reference for the hydrogen blends,
where the specific gas constant varies between parcels.

Run 1, 2, 4, 8, 16, 32 and 64 equal implicit Euler steps to 10 s
from the same state, using predicted coupling in observation mode.
Keep the mesh fixed. The initial inverse CFL floor `100 m / (2 cₛ)`
is about 0.120 s, below the finest step of 0.15625 s. The next
halving would violate it. Check the actual floor on every step and
retain the original mass and energy balance tolerances. Record the
largest floor at each level.

The accepted parcels provide a separate closure check. Compare
`p̄ V / (m Rs)` to `Σ mⱼ Tⱼ / m` at 10 s, where `m = Σ mⱼ`.
The hypothesis is that both the absolute pressure rise error and
the absolute temperature gap decrease with every halving. Record
the signed errors and any failures. The two errors are related by
the energy balance, so they do not count as independent evidence.
No order, pressure accuracy threshold or spatial convergence is
assumed. This numerical test does not qualify the equipment or a
physical network.

### Results of the refinement runs

The [test](../../../back/crates/gazflow-core/tests/transient_coupling_audit.rs)
at protocol revision `d13f33f6` started at a mean pressure of
2,999,991.356 Pa. The analytical rise was 245,401.507 Pa, giving
3,245,392.863 Pa at 10 s. The maximum measured inverse CFL floor was
0.120050838 s at every level. All 127 steps passed the mass, linepack
and internal energy checks. The table gives the computed rise minus
the analytical rise and the EOS temperature minus the parcel mean.

| Steps | Step (s) | Rise error (Pa) | Temperature gap (K) |
|---:|---:|---:|---:|
| 1 | 10 | +963.501022 | +0.08046341 |
| 2 | 5 | +240.060397 | +0.02004780 |
| 4 | 2.5 | +60.085813 | +0.00501786 |
| 8 | 1.25 | +15.025656 | +0.00125481 |
| 16 | 0.625 | +3.756672 | +0.00031373 |
| 32 | 0.3125 | +0.939184 | +0.00007843 |
| 64 | 0.15625 | +0.234797 | +0.00001961 |

Both errors decreased at every halving. The pressure error fell by
roughly a factor of four each time, with observed orders from 1.998
to 2.005 for this final mean pressure only. This result gives no
general second-order estimate for implicit Euler or for local pressures.
The single-step result overestimates the rise by 0.393% even though the
homogeneous replay gives zero residual. The replay compares the gas
before the [storage response](02-pipe.md#coupled-thermal-analysis).
The accepted energy ledger uses the computed pressure work and can
close while hydraulic storage and parcel temperatures still disagree.
In fact, for this control with exact mass and energy balances, a rise
error `δp` implies a temperature gap `V (1/Rs − 1/cp) δp / m`.
