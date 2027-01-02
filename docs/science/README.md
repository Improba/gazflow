# GazFlow v2 scientific model

[Documentation](../README.md) · [First study](../quickstart.md) · [Validation matrix](validation/README.md) · [Model limitations](limitations.md) · [Data sources](../sources.md)

For a new study, read the [model conventions](model/00-conventions.md) and [input requirements](#preparing-the-inputs). To review an existing result, trace the [physical assumptions](#from-flow-to-gas-inventory), [numerical checks](#checking-the-numerical-solution) and [type of evidence](#interpreting-the-evidence) before comparing [timings](../performance.md).

For transient resolution, compare [space and time controls](model/refinement68.md)
and [between-sample excursions](validation/precision80/README.md). The
[compact comparison](model/memory79.md) retains fewer states. Use full
histories for independent probes and balance audits.

## Pressure waves in gas networks

A valve manoeuvre changes pressure at the valve and launches a wave
along the pipe. A change in gas composition travels with the gas. These
signals can arrive at very different times. In a gas initially at rest,
a wave travelling at an assumed 400 m/s takes 25 s to cross 10 km.
At a junction, part of the wave can return along the incident pipe.

The standard transient solver integrates the [pipe equations](model/02-pipe.md).
For a rapid event, check the pressure minimum, its timing and the
[available operating margin](validation/impact98.md). A small mass
balance residual alone cannot establish that the minimum is accurate.

| Question | Check |
|---|---|
| Can the selected grid resolve a small disturbance? | The [grid selector](validation/dispersion82/README.md) ranks fixed steps and cell lengths under linear acoustic assumptions. |
| Can the observations resolve the front? | The [sampling control](validation/front90/README.md#sampling-control) applies the same reconstruction to an exact step. |
| Is the wave travelling and reflecting as predicted? | A separate [Rust characteristic calculation](validation/acoustic99/README.md) follows waves on horizontal, lossless networks with constant wave speed and grid-aligned travel times. |
| How well does the main solver reproduce a pressure dip? | The [matched-stage comparison](validation/waves100/README.md) examines phase error and damping on passive networks. The [full TR-BDF2 comparison](validation/waves105/README.md) separates space and time refinement. |
| Is the pressure consistent with the transported gas? | The [parcel integral](model/coupling101.md) checks an ideal gas with composition and temperature fronts. Use the [cell audit](validation/front104/README.md) to detect errors hidden in a pipe mean. |
| Can an ideal gas front be captured without adding cells? | [Volume-based storage](validation/front109/README.md) retains the covariance between specific gas constant and temperature on adiabatic pipes. |
| Which grid fits my acoustic calculation budget? | [Planning by cell-steps](validation/waves110/README.md) compares fixed steps on a linear wave model and tests them on the implicit solver. |
| How well are transport properties and friction constrained? | [Pure hydrogen viscosity](validation/viscosity111/README.md) tests a corrected correlation on two experiments. [Superpipe](validation/field112/README.md) compares steady pressure gradients in air at measured gas properties. |
| Would a pressure error change a detector decision? | [Test 11](validation/experimental103/README.md) compares hypothetical trigger times with laboratory nitrogen records on a fixed clock. |
| Has the implicit stage converged? | The optional [Newton direction check](model/verify98.md) examines a passive stage at its returned state. It cannot certify the wave shape. |

The characteristic calculation and Newton check are developer tools.
Neither changes the solver used by default in the web, desktop or CLI workflows.

## Principles

**What question does the simulation answer?** A steady-state study seeks a
state consistent with inflows, outflows and controls. A transient study starts
from an initial state and tracks how the network evolves. Even when the initial
pressure is adequate, the gas available in the pipes may decrease over the day.
Check both the trajectory and the final inventory to determine whether the
schedule could be repeated the next day.

The v2 overview dates from **22 December 2026**. Later campaigns are listed in the [dated reports](#dated-reports).
Each benchmark records its own revision, data and protocol. The figures below
come from several campaigns. The [use case register](../plans/plan-implementation-simone.md#register-of-23-use-cases) tracks decisions on
replacing SIMONE separately. There are **22 reproducible workflows across 23 use cases**. Some remain limited to a benchmark or lead to rejection.
This count includes [scaling with independent network patterns](validation/transient/replication/README.md) and
[forecasting a periodic series](../testing/observation-prevision-r12.md). [Accident physics](validation/transient/e06/README.md) still lacks a complete
reference case. See the [gaps by use case](../plans/ecarts-simone.md). None of the four families meets
all replacement criteria. The [public data plan](../plans/parite-donnees-publiques.md) lists the tests completed
and the evidence still needed for each use case.

## Transient pipe storage

Transient simulations use a single default storage law with no need to enable
an option. This has been the default since 24 December 2026 and has applied
to coupled thermal simulations since 25 December. Gas temperature changes
with compression or expansion, adiabatically during a rapid maneuver, then
relaxes toward the wall temperature over a calculated heat transfer
timescale. For a DN500 pipe at 70 bar, this takes roughly a minute with
flow and several minutes at rest. A sudden closure therefore propagates at
the adiabatic speed of sound, which for methane is 20% higher than the
isothermal speed at 40 bar and 32% higher at 100 bar. The pressure surge
follows `ρ c Δv`. A ramp lasting several hours stays within 0.03% of the
isothermal calculation. With thermal coupling, the same relaxation follows
the heat transfer in the study’s thermal model. The `isothermal` and
`isentropic` laws remain available in `model_options.pipe_storage` outside
coupled thermal simulations. The result stamp identifies the law used.

Only the radial model in coupled thermal simulations accounts for the steel
wall’s heat capacity. In other models, the wall stays at the reference
temperature. Over timescales from a minute to an hour, this removes roughly
a third of the temperature difference that real gas would retain. Free
convection in stationary gas is known only to within a factor of two.
[Equations, tests and cost](model/02-pipe.md#thermal-relaxation-storage) · [Model limitations](limitations.md)

Many earlier transient network results predate this change and used
isothermal storage. Each report identifies the law or includes a dated
note. Standalone studies (vessel, nitrogen tube, reservoir) have their
own thermal assumptions.

## Which settings can be reused?

| Question | Test and conclusion |
|---|---|
| Does continuity depend on tolerances? | [Final refinement](validation/planning/newton50/README.md) is conditional. The 24 default synthetic outputs retain their fingerprints. On [GasLib-11](validation/transient/b14/precision50/README.md), the balance defect decreases under nominal conditions and increases slightly at peak demand with speed support. Without speed support, the peak pressure shortfall remains 26,544 Pa. |
| Will the same controls work with different demand? | On the [modified 4197 network](validation/transient/c05/nomination50/README.md), flow continuation yields solutions for all three points, but all violate the study limits. Point 1590 subsequently passes the pressure and balance checks after correcting the initial pressure and tightening tolerances. Restoring linepack requires an additional control action at midnight. |
| What if a mixing loop is nearly stagnant? | The [single-inlet composition calculation](validation/transient/c05/melange50/README.md) recovers all six rejected points out of sixteen. A flow on the order of roundoff cannot establish what gas is actually present, even when it determines the computed value. |
| Do the next day's data confirm the announced choice? | The [D+1 benchmark](validation/planning/replan50/README.md) retains the 300 s forecasts and recomputes simulated outcomes at 150 s. The initial profile confirms all three preregistered choices. With a shifted peak, mode changes alter the grid. The [flow check](validation/planning/bilan52/README.md) restores balance for the hold strategy with identical states. Ranking remains on hold. |
| Has network blowdown been verified? | On the [twenty-branch benchmark](validation/transient/e06/branches50/README.md), 11 of 24 event times are too early under adiabatic conditions. The [wall test](validation/transient/e06/branches50/thermique.md) reverses the sign of the discrepancy at small openings. [Reducing the effective area](validation/transient/e06/branches51/README.md) makes all nine small-orifice delays too long. |
| Can a mixture be treated as pure methane? | The [48 mixture equilibria](validation/hydrates-e08/melanges50/README.md) remain outside the scope of E08. With a synthetic dew point and a pure methane assumption, 27 would be classified above the boundary. |

## How can a decision be checked between readings?

- **Nitrogen expansion.** The CLI and API [ideal solution for an isolated tube](validation/transient/e06/tube49/README.md) conserves mass on each side. Comparison with [16 sensors](validation/transient/e06/tube49/mesures/README.md) shows that the solution overestimates pressure drops after the theoretical return time. The [real-nitrogen Euler calculation](validation/transient/e06/tube49/paroi/README.md) separates friction and heat transfer. With steel, the bias is +0.421 bar and the mean absolute error is 0.464 bar across the 189 points concerned. The browser displays four precomputed series. The network engine's scope remains unchanged.
- **Recovery after journal loss.** The [live copy](../testing/reprise49/README.md) contains 24 actions. [Restoration after an incremental transfer](../testing/reprise50/README.md) recovers 62 with the same journal head and receipts. These operations assume that inputs are available separately.
- **Vessel pressure.** Compare [time to reach the target](validation/transient/e06/cuve/etude/README.md) with no heat input, at constant temperature or with a specified conductance. The CLI and browser use the same equations. Independent quadrature checks 36 crossings.
- **Linepack and regulation.** The [continuous calculation after a flow reduction](validation/transient/regulation47/README.md) brackets the second valve opening and minimum linepack in two 16 s cases. With [separate measurement and control delays](validation/transient/regulation49/README.md), 22 of 28 scenarios last 24 s. The late crossing of the minimum in case A illustrates the risk of too short a horizon.
- **Reflection.** In [five air networks](validation/transient/e06/retours47/README.md), amplitude agreement may improve while timing discrepancies persist. The [worked exercise](validation/transient/e06/retours47/exercice.md) shows when a signal can reach a sensor. Pipeline accidents remain outside the accepted scope.
- **Unavailable balance.** [Local flows and inventories](../testing/surveillance47/methode.md) may flag a persistent deficit for investigation. Shared biases limit what can be inferred.
- **Midnight restart.** [Two GasLib-582 scenarios](validation/planning/replan49/README.md) compare carrying forward the 21 h inventory with reconstruction from 18 h. Two pressures and one withdrawal reduce inventory errors to 10.48 and 65.29 kg. The check uses 566 unobserved pressures. The decision excludes midnight readings received at 0 h 05.
- **Balance over 48 h.** In the legacy engine, the hold strategy exceeds 10⁻⁷ kg despite small residuals at each step. The [pipe-by-pipe breakdown](model/07-numerics.md#distinguish-a-sum-error-from-a-residual-that-repeats) and [first corrected replay](validation/planning/replan49/rapport_e.json) isolate a numerical effect. The [integrated replay](validation/planning/replan50/README.md) repeats the same day and checks modes and balances before comparing costs.
- **Late forecast.** Distinguish a [stale measurement](../testing/prevoir47.md) from a [missed delivery deadline](../testing/prevoir47b.md). Targets from outage periods are used for scoring after issuance.

| To… | Start with… |
|---|---|
| Understand the inputs and calculation | [Units and boundaries](#preparing-the-inputs), [equations and balance](#from-flow-to-gas-inventory) |
| Check a study | [Numerical solution](#checking-the-numerical-solution), [criteria and counterexamples](#interpreting-the-evidence) |
| Compare GazFlow with SIMONE | [Triangle and hydrogen](#comparisons-with-simone), [run times](#measuring-performance) |
| Audit a result | [Equations and source files](#from-equations-to-code), [reproduction](#reproducing-a-result) |

## Choosing a check

| Question | Tests and results |
|---|---|
| What can we conclude about public use cases? | [Latest tests and limitations](../plans/essais-reprise.md) · [Six decisions to test](../plans/six-chantiers.md) |
| Are the limits and setpoints justified? | [Minimum pressures and traceability](validation/nominations/gaslib39/README.md) · [Regulation at a travel limit](validation/transient/manoeuvres40/README.md) · [Time available before the first return](validation/transient/regulation46/README.md) |
| Is there enough linepack for tomorrow? | [Check the published mass balance](validation/transient/c05/pilotage42/README.md#inventory-published) · [Reconstruct the midnight state](validation/planning/replan42/README.md) · [Costs and linepack over 48 h](validation/planning/actif40/README.md) |
| What does it cost to simulate a day on the large network? | [4,197-node network](validation/transient/c05/echelle40/README.md) · [Mixture transport](validation/transient/c05/colonnes45/README.md) · [Transport cost on 4,197 nodes](validation/transient/c05/profil46/README.md) · [Reproducibility with two and four threads](validation/transient/c05/stabilite46/README.md) |
| Are delivery flows observable? | [Check a delivery using a buffer volume](model/12-offline-estimation.md#verify-a-delivery-with-a-buffer-volume) · [Mass registers](model/12-offline-estimation.md#mass-index) · [Balance availability](model/12-offline-estimation.md#availability-of-section-wise-balances) · [Alarms and observations](../testing/surveillance40.md) |
| Can demand be forecast when readings arrive late? | [Forecasting during outages](../testing/prevoir45.md) · [Forecasting with delays](../testing/prevoir46.md) |
| Do reflected waves have the right amplitude? | [First wave at the junction](validation/transient/e06/te46/README.md) · [Measured delays and wave returns](validation/transient/e06/ondes45/README.md) · [Acoustic damping and heat losses](validation/transient/e06/ondes46/README.md) · [Compare heat transfer with measurements](validation/transient/e06/detente/experience42/README.md) |

## Preparing the inputs

Network simulation covers intact pipes, single-phase gas and subsonic flow.
Standalone closure, rapid expansion and hydrate tests have their own
assumptions. Review the [physical and numerical exclusions](limitations.md) before choosing
a scenario.

1. **Fix the network revision.** Check lengths, diameters, roughness,
   elevations, arc directions, connections, equipment in service and limits.
   Identify imported data and decisions added to the study.
2. **Specify the boundaries.** Distinguish prescribed pressure from an
   admissible bound and prescribed flow from flow to be determined. Identify
   the source that balances the network. Its flow may differ from the
   nomination if it offsets fuel use or an inventory change.
3. **Define the gas.** Supply normalized mole fractions and temperature in
   kelvins. The core defaults to GERG-2008 and Colebrook-White with no
   convective term, coupled thermal model or gas quality transport. Check
   the [effective options](model/00-conventions.md#serialized-options) in the result because scenarios can override them.
4. **Timestamp demand and measurements.** Distinguish elapsed physical time,
   local time, time zone and the time when each observation becomes available.
   A [gas day](../testing/transient-timeline-b09.md) can last 23, 24 or 25 h.

| Quantity | Core convention | Common pitfall |
|---|---|---|
| Pressure | Absolute Pa, 1 bar = 100,000 Pa | Add local atmospheric pressure to a gauge value in barg. |
| Flow | kg/s positive from start to end, nodal injection positive into the network | A negative sign in a pipe indicates reverse flow. |
| Reference volume | `Q₀ = ṁ / ρ₀`, with `ρ₀` at the declared composition and conditions | GasLib uses 273.15 K and 101,325 Pa. A volume at 15 °C requires conversion. |
| Gross energy | Reference volume multiplied by the gross calorific value on the same basis | Integrate over measurement intervals, accounting for changes in gas and conditions. |

[Conventions and conversions](model/00-conventions.md) · [Calorific value and Wobbe index](model/calorific-iso6976.md) · [Interval metering](model/comptage-energie-e04.md)

## From flow to gas inventory

### Pipes and networks

The equation of state relates pressure, temperature and composition to density
`ρ`. At steady state, pressure loss depends on factors including friction,
elevation change and flow direction. The [pipe law](model/02-pipe.md) specifies the pressure
used to evaluate properties and the residual in Pa². At junctions, inflows,
outflows and external injections must balance.

In a transient, flows at opposite ends of a pipe can differ. For an
[isothermal cell](model/02-pipe.md#transient-isothermal-cell) with cross section `A`, length `Δx` and fixed composition,
the core sums the masses in two half-volumes. With backward Euler and both
flows oriented from port 1 to port 2, this gives

```text
ρ₁ = ρ(p₁, T, composition)          ρ₂ = ρ(p₂, T, composition)
M = A Δx (ρ₁ + ρ₂) / 2                                    [kg]
F_masse = (Mⁿ⁺¹ − Mⁿ) / Δt + ṁ₂ⁿ⁺¹ − ṁ₁ⁿ⁺¹ = 0             [kg/s]
```

These equations describe `pipe_storage: isothermal`. By default, storage
density is `ρ(p, T + θ)`, where the temperature offset `θ` follows compression
and then relaxes toward the wall temperature. This [thermal relaxation storage model](model/02-pipe.md#thermal-relaxation-storage) behaves adiabatically for rapid operations and isothermally for slow
changes.

**Balance example.** If 12 kg/s enters and 10 kg/s leaves for 300 s, the
cell gains 600 kg. Internal flows cancel when summed over the network. To
check the gas inventory, or *linepack*, compare its change with cumulative
injections less deliveries and fuel drawn from the network. Count each
withdrawal only once. A signed daily balance near zero can hide two opposing
errors. Also check local discrepancies and the maximum per step.

### Stations, temperature and composition

Bypass, operation and shutdown impose different relations at the station
terminals. Examine the active mode, setpoint, binding limit, available power
and fuel use. Distinguish a [generic envelope from a characterized machine](model/04-station-control.md#modeling-levels).
A setting allowed by the former may fall outside the latter's map.

With coupling enabled, the [thermal balance](model/05b-transient-thermal-coupling.md) and [composition transport](model/06a-transient-quality-coupling.md)
also track heat exchange and the movement of gas parcels. Check transfer
directions during flow reversal and the balance for each constituent. Two
schedules delivering the same volume can supply different amounts of energy
if the calorific values differ.

## Checking the numerical solution

Start with the [numerical settings](validation/constants86/README.md)
and identify the equations, units and resolution. A manufactured field
tests [individual cell residuals](validation/manufactured92/README.md).
On ideal linear waves a [pressure-only reduction](validation/generated78/schur87.md)
checks the same discrete equations independently of Newton. A
[travelling-wave solution](validation/holdout97/README.md) instead tests
the error of the numerical trajectory against the continuous equations.
For changing gas, check [stage composition and temperature](model/coupling94.md)
even if the accepted balances close.

To separate numerical effects, compare [five nested runs](model/refinement68.md)
at common times. For a planning study, check the [history eligible for reuse](model/checkpoint67.md)
and retain a fresh replay for confirmation.

The [solver](model/07-numerics.md) assembles residuals and their derivatives, solves sparse linear
systems and updates the unknowns using Newton's method. The core defaults
to backward Euler with adaptive step doubling. TR-BDF2 is available with two
implicit stages. Numerical tolerances apply to solver-defined quantities.
They do not determine the accuracy of field pressures.

| Stage | What to check | Documented example |
|---|---|---|
| Initialization | Recover equilibrium before the first change in control. | [B14 and correction of the zero check](validation/transient/b14/equilibre-initial.md) |
| Integration | Record accepted and rejected steps, step limits and events. Distinguish output frequency from internal step size. | [Hourly output on 135 nodes](validation/transient/b13/README.md) |
| Refinement | Replay identical controls with a finer time step and mesh. Compare common times and check extrema. | [Three days on six grids](validation/transient/b14/maillage11.md) |
| Conservation | Compare inventory with flows, local discrepancies with cumulative values and each with the stated thresholds. | [External balance for the 582 network](validation/nominations/c12-day582/README.md) |
| Service | Examine all bounds, observation coverage and permitted controls. | [A completed day with out-of-bounds pressures](validation/transient/c05/README.md) |

Across the 18 GasLib-11 refinement runs, the largest difference between the
coarsest and finest grids at common times is **13.43 Pa**. It occurs at
`entry03` ten minutes after the peak begins. The smallest observed margin,
**5,750 Pa**, occurs on another day with an outage. This sensitivity test
does not bound errors between steps.

## Comparisons with SIMONE

### Triangular network over 24 h

The [plots published by Pambour et al.](validation/transient/osiadacz_triangle/protocol.md) allow comparison of seven series
at 49 times, including the initial state. The reference case uses Papay,
Colebrook-White, one cell per pipe and a prescribed 180 s step with TR-BDF2.
Inputs to the calculation are independent of the curves used for scoring.

![Of the 49 times, counts within reading precision are 5 and 4 for pressures, 42 for inlet flow, 13, 12 and 49 for the pipes, and zero for linepack.](../assets/triangle-simone.svg)

[Enlarge chart](../assets/triangle-simone.svg)

The assumed reading precision is 0.01 bar, 0.3 Sm³/s or 0.002 million Sm³,
depending on the quantity. Maximum discrepancies reach **0.0583 bar** for
pressures and **0.787 Sm³/s** at the source. Linepack is lower at every
time, with a maximum discrepancy of **1.13%**. Changing only the gas
pseudocritical parameters reduces that maximum to 0.24% and reverses the
sign of the bias. Check sensitivity to gas properties before attributing
the discrepancy to the time step.

[Table of biases, maxima and variants](validation/transient/osiadacz_triangle/simone.md) · [Data and assumptions](validation/transient/osiadacz_triangle/README.md)

### Hydrogen and prescribed inputs

For [TransHyDE](validation/transhyde/README.md), pressure calculations use prescribed flow and a calibrated
resistance for each pipe. The linepack check reuses terminal conditions.
This experiment does not demonstrate autonomous prediction for the entire
network. Direct comparison still requires fully specified inputs and
corresponding numerical outputs from both engines.

## Interpreting the evidence

The [validation matrix](validation/README.md) lists the reference, thresholds and initial data for
each case. Three questions call for different forms of evidence.

### Does the engine compute the stated law?

The [NIST GERG-2008 grid](validation/cases/gerg-nist-grid/README.md) combines seven compositions, seven pressures from
1 to 250 bar absolute and six temperatures from 250 to 350 K. Ten properties
across 294 states are compared with the NIST C++ implementation at a relative
tolerance of 10⁻⁶. A separate density inversion test on 300 states retains
three local slope reversals. The [Joule-Thomson coefficient check](validation/cases/gerg-nist-grid/README.md#speed-of-sound-and-constant-enthalpy-expansion) also
uses 1,176 enthalpy inversions. Agreement between implementations does not
measure deviation from real gas behavior.

### What do independent measurements show?

- For [methane-hydrogen mixtures](validation/h2-binary-thermophysics/README.md), 62 of 391 densities and 7 of 9 sound
  speeds differ from measurements by more than the published expanded
  uncertainty. These uncertainties apply to the measurements.
- For [pure hydrogen](validation/h2-binary-thermophysics/detente-h2/README.md), the Joule-Thomson coefficient has the observed sign
  in all 84 states. The mean absolute error is 0.00378 K/MPa. Nineteen
  discrepancies exceed the standard uncertainty.
- For [nitrogen expansion at 5.13 MPa](validation/transient/e06/detente/paroi_reelle/README.md), friction reduces mean absolute
  error from 2.339 to 0.994 ms over 42 delays with HEOS. Measurements show
  no sign of the predicted 15 bar drop at PT213. With [heat transfer and   a steel wall](validation/transient/e06/detente/thermique40/README.md), this false prediction disappears. Error falls to 0.352 ms
  on the same tube. The [rupture prototype](validation/transient/e06/rupture40/README.md) examines reflections in a
  different network with an ideal gas. This experimental comparison does
  not apply to it.
- Two [dissociation series](validation/hydrates-e08/validation40/README.md) add 22 compatible in-domain measurements, six
  in excluded bands and nine outside the pressure range. For two separate
  dew point measurements, the prototype underestimates temperature by more
  than 4 K.
- For [methane hydrates](model/hydrates-e08.md), diagnosis requires the local dew point and its
  uncertainty. The published [Bukacek](validation/hydrates-e08/rosee/bukacek/README.md) range starts at 288.706 K, above
  the diagnostic maximum of 284.01 K. Extrapolating this correlation cannot
  supply the missing measurement.

### Can we trust the minimum pressure during expansion?

In a frictionless tube, the reference solution predicts constant outlet
pressure until the wave returns. For nitrogen, the numerical calculation can
produce an artificial dip of 42 kPa. An [exact cell average](validation/transient/e06/detente/amorcage/ideal.md) is insufficient
to reconstruct pressure at the boundary.

![Frictionless nitrogen with 2,048 cells. Initialization reduces the initial error but timing is less accurate for small pressure drops.](../assets/detente-sonique.svg)

[Analytical initialization](validation/transient/e06/detente/amorcage/raffinement-heos.md) reduces the dip to less than 0.2 kPa. At the
ten probes where the calculation predicts a 2 bar drop, the mean absolute
crossing-time error rises from 21.33 to 34.95 µs. These errors are measured
against a mathematical solution. The test excludes friction, actual opening
time and phase changes. The network model's scope remains unchanged.

For [two methane and argon tests](validation/transient/e06/detente/groves/README.md), the reduced profile of an ideal expansion
is compared with 53 graphical readings. Normalization uses observed peaks.
It assesses neither crossing times nor conditions at the rupture.

### How does blowdown speed affect the result?

![Two air vessels. The model without heat exchange tracks rapid blowdown better. For slow blowdown, the constant-temperature calculation is closer to measurements.](../assets/decharge-cuves.svg)

In the [small vessel](validation/transient/e06/cuve/README.md), air expands rapidly and cools. In the large vessel,
the narrower neck allows more time for heat to enter. GazFlow computes both
[thermal limits](model/blowdown-e06.md) and tracks energy carried away by the gas. This standalone
benchmark does not simulate a pipe rupture.

For a [wall with finite conductance](validation/transient/e06/cuve/echange53/README.md), three scenarios are compared with
the same 96 pressure readings. The 100 W/(m²·K) case minimizes the mean
absolute error across the five curves. The 10 W/(m²·K) case intersects the
most published uncertainty rectangles. These observations cannot establish
the actual coefficient. On the [twenty-branch network](validation/transient/e06/branches53/README.md), a different law
based on local flow delays all 24 crossings too much.

### How does the wall exchange heat with multiple gas batches?

The [radial pipe model](model/05b-transient-thermal-coupling.md) evolves temperatures jointly for gas batches and
the wall cells they touch. In the [symmetry test](validation/transient/paroi53/README.md), processing contacts
sequentially introduced a 0.479 K discrepancy over 600 s despite an intact
overall balance. Simultaneous calculation keeps the batch at 300 K in both
pipe orientations.

### Does the scenario deliver the expected service?

| Question | Result and scope |
|---|---|
| Is demand feasible? | [NoVa](model/08-nova.md) distinguishes a replayed point, proven infeasibility and a search with no verified point. The [nominations](validation/nominations/README.md) document the gas, permitted controls and [how to read margins in the browser and CLI](validation/nominations/README.md#read-pressures-and-reproduce-the-calculation). |
| Can GasLib-582 pass a full day with compression? | [Both days on `cold_3104`](validation/nominations/c12-day582/README.md) pass with a maximum cumulative solver defect of 4.7221 × 10⁻⁸ kg. Source 28 balances the network. The transient simulation covers 568 nodes. Islands without storage are checked separately. These results leave `mild_618` unresolved. |
| Can GasLib-4197 recover its initial inventory? | For [nomination 1590 with relaxation](validation/transient/c05/pilotage60/README.md#end-of-day-pressure-at-uniform-classes), the controller adds 1,027.876 Pa to the last pressure setpoint at source 11. At 37.5 s, the final deficit is 0.760 kg with uniform bins and 0.809 kg with 120 refined pipes. Actual availability of this pressure remains unverified. |
| What is the effect of grouping parcels? | With [fixed controls](validation/transient/c05/pilotage60/README.md#composition-front-under-fixed-commands), refining 120 pipes reduces the maximum discrepancy relative to fine bins from 10.866 to 1.940 Pa at 37.5 s. This comparison covers hourly pressures. Error between observations remains unknown. |
| What happens in the original GasLib-4197 case? | The [C05 day](validation/transient/c05/README.md) without reduction reaches 24 h with 701 nodal pressures out of bounds at the end. Capping parcels at 256 per pipe stops the calculation before 24 h. |
| What changes when controls are adjusted? | On the [modified network](validation/transient/c05/echelle40/README.md), 38 pressures and one flow remain incompatible with the original limits. Even after widening these limits at startup, two pressures are too low at 4 h 25. |
| Does the variant carry the same linepack forward? | The [modified day](validation/transient/c05/echelle40/journee.svg) ends at +316 t with out-of-bounds pressures at 212 of 302 step ends. |
| Would another nomination on the 4,197-node network suffice? | A strict reading of the published bypasses rules out [2,859 steady-state starts](../../scripts/r08-4197/nominations.md). Allowing local inventory to decrease over 24 h, the [sector 110 balance](../../scripts/r08-4197/inventory.md) rules out 2,843 and leaves 16 undecided. |
| Does conservation hold at scale? | The [synthetic 4,224-node benchmark](validation/transient/replication/README.md) comprises 2,112 independent pairs. After a [numerical correction](model/07-numerics.md#precision-close-to-rounding), all 48 cases pass. The maximum defect per step is 6.7812 × 10⁻⁹ kg against a limit of 10⁻⁸ kg. [Earlier tests](validation/transient/replication/echelles.md) remain available. |
| Can a hidden flow be reconstructed elsewhere? | In the [H₂-SimNet transfer test](validation/series/h2-simnet-transfert/README.md), the mean absolute error is 0.04043 kg/s over 22,223 simulated times. The maximum of 1.173 kg/s exceeds the 0.5 kg/s cap despite 97.35% coverage. |

On a single pipe, [optional conflict handling](model/d02-fenetre-conflit.md) compares window and snapshot
uncertainties. The [three-day benchmark](../testing/observation-prevision-r12.md) combines hidden sensors, a
measurement fault, interruptions and a forecast at several horizons.

For estimation, separate observations used for fitting, those available at
decision time and those reserved for verification. Check [observability](model/estimation-d02-mesh.md)
before interpreting a small residual. In a passive network, a pipe can belong
to several loops. The [reconstruction test](../testing/estimation-d02-multiloop.md) jointly checks hidden pressures,
flows and cases in which measurements no longer support publishing a state.
Compare the protocols for a [simulated gas pipeline](validation/series/h2-simnet-d02/physique/README.md) and a [compressed air network](validation/series/eng2s-d02/README.md).

![Pressure error of 246 Pa for a snapshot versus 1,645 Pa for persistence. Flow error of 0.0314 versus 0.2355 kg/s.](../assets/mesures-masquees.svg)

In the [two-loop test](validation/series/d02-dynamic/README.md), persistence carries forward the previous snapshot
estimate. The window reuses up to ten minutes of pressure history. It recovers
two missing measurement times at the cost of slightly higher pressure error
at common times. This result depends on the simulated trajectory and
available sensors.

### What do delivery and operating tests show?

* In the [Foothills energy report](validation/comptage-e04/foothills/README.md), shifting gross calorific values by one day improves the cumulative result but causes 15 of 16 daily reconciliations to fail.
* In the [two-regulator cascade](validation/distribution/e05/cascade/README.md), increasing the diameter from 63 to 90 mm changes the margin from −185 to +50 Pa at the same withdrawal. The independent solution also checks flow direction in the loop.
* When the forecast is lost, [independent balances](../testing/r14-inventaires.md) detect three additional losses on the benchmark. One false alarm and a worst-case delay of 240 s remain.
* Constant speed predicts that the [air-driven pig](validation/racleur-e02/README.md) will arrive 1.48 s late. The [hydrate series](validation/hydrates-e08/semenov/README.md) adds six in-domain comparisons. Each model retains its own limitations.

### Is restoring linepack by midnight enough?

Mass change over an interval equals final mass minus initial mass. The
conservation defect also subtracts the integrated net inflow. A near-zero
defect is therefore compatible with substantial inventory depletion. For
two published fields, the [table in the UI](../quickstart.md#check-the-next-days-linepack) shows mass changes alongside
the signed pressure difference at the node with the largest absolute
difference.

On [GasLib-135](validation/transient/b13/pointes/campagne/stock/README.md), repeating the same profile seven times loses 1,719 t.
The [daily controller](validation/transient/b13/pointes/campagne/stock/pilotage/README.md) estimates the impulse response, propagates delayed
effects through a triangular system and corrects discrepancies after nonlinear
replay. All seven overnight inventories stay within 350 kg of the initial
value in the adaptive 900 s check. Yet by the end, pressure at `sink_95` has
fallen by 5.117 bar. The schedule preserves mass within this tolerance for
seven days. It does not demonstrate a periodic cycle or optimal energy
management. The [second week](validation/transient/b13/pointes/campagne/stock/quinzaine.md) compares three control sequences without
reinitialization. Only extrapolating the last three peaks meets all fourteen
closing targets under forecast demand. A peak error of 0.1 percentage point
is enough to lose this result. A new projection and adjustment of the six
remaining days restore mass to the target band from day 9 onward. The first
eight days remain unchanged.

On [GasLib-582](validation/planning/decision38/README.md), quantities delivered to each customer are identical at
the times checked. Changing suction pressure affects fuel use and shifts
some purchases in time. The economic ranking therefore depends on the tariff
and when it applies. The report lists balance failures, including those
during refinement.

### Does a better average protect against peak errors?

On [public ODRÉ series](../testing/forecast-d03/variation-odre.md), hourly correction improves the average in five
of ten comparisons but worsens peak error in nine. Each comparison uses the
same hours for both methods. Observation availability remains an assumption.
The variant remains experimental.

## Measuring performance

The [27 December campaign](validation/README.md#qualification-of-work-package-60) distinguishes three measurements. The [80 Newton pairs](model/newton60.md#comparison-as-of-december-27-2026) compare two methods with identical settings. The [daily simulations on 4,197 nodes](validation/transient/c05/pilotage60/README.md) vary step size and composition bin resolution. For the
[20 s thermal startup](model/demarrage60.md#results-at-20-s), streaming-only monitoring reduces peak memory by
a factor of 54.6. Step damping then reduces rejections from 311 to 137.
Thermal timings come from one run per variant.

The [22 December report](validation/benchmarks/performances-22-decembre.md) separates the 54 measurements at revision `1c341f2`
from daily simulations in earlier campaigns. A steady-state solve, transient
integration and a complete command cover different operations. For each
comparison, also record starting conditions, final inventory and any changes
to limits.

**Large-network reproducibility.** For a [controlled day](validation/transient/c05/stabilite46/README.md) on 4,197 nodes
with 39 modified limits, the four commands with a prepared initial state
take at most 144.97 s. Exported pressures, flows and balances agree at all
325 step ends with two and four threads. The maximum reconstructed mass
defect is 8.500 × 10⁻⁸ kg. This comparison on a shared workstation cannot
determine the thread count for other networks. Integrated measurements of
the transport optimization show regressions on two pairs despite gains on
the benchmark.

**Reusing identical states.** The [direct-mode cache](model/01-gas.md#reuse-a-direct-evaluation) stores GERG values
and derivatives without rounding pressures. The [582-node compression benchmark](validation/planning/cache42/README.md) compares every step and the restart state under identical
controls. Gains depend on exact state repetition.

**User-perceived time.** The [initial local engine comparison](validation/transient/b13/pointes/campagne/cli.md) distinguishes
direct GERG from an isothermal table at identical prescribed flows. Median
process times with the table range from 4.88 to 13.60 s. A converged day
at 60 bar absolute can exceed a bound. The [52 and 53 bar variants](validation/transient/b13/pointes/campagne/consigne.md) check
injections, coverage and linepack before any decision.

On the [day with replenishment](validation/transient/b13/pointes/campagne/stock/grilles.md), the CLI process with a table and a fixed
600 s step takes a median of 6.178 s. Maximum hourly differences relative to
75 s are 14.37 Pa at nodes, 0.00263 kg/s at pipe ends and 5.23 kg in linepack.
However, the maximum flow difference reaches 0.0272 kg/s at intermediate
times. [Reducing the step at each slope change](validation/transient/b13/pointes/campagne/stock/grilles.md#also-control-the-intervals) brings it down to
0.00353 kg/s across 156 times for a median duration of 6.478 s. The seven-day
check uses a 150 s reference and covers 1,092 common times without
interpolation.

**Practical target on 21 December.** On the quiet GasLib-135 day at 300 s,
the 5 to 10 s range applies to simulation time. A shorter time is acceptable.
The three new tests yield 9.593 to 10.065 s. Reports still show the historical
2 s threshold. The [comparison of four ramps](validation/transient/b13/pointes/campagne/README.md) and [targeted recalculation of minimum linepack](validation/transient/b13/pointes/minima.md) distinguish simulation time, benchmark process time,
hourly error and the effect of internal times. Numerical criteria remain
unchanged. The [nodal check](model/07-numerics.md#pressure-and-linepack-at-end-of-time-step) runs before the service reduces the outputs.
The [4,197-node network](validation/transient/replication/interconnexion.md) tests mass conservation with exchanges between
cells in a constructed case.

**Reference day.** On the [revision measured on 20 December](validation/benchmarks/d14-full-networks/bilan-20-decembre.md), the GasLib-135
simulation takes a **median of 9.858 s** over five runs after warm-up with
no per-phase timing. None meets the internal 2 s target. On the triangle,
the **30.287 ms** median covers the entire process including startup and
export. These timings answer different questions.

[GitHub check No. 135](validation/benchmarks/d14-full-networks/bilan-20-decembre.md#github-regression-check-on-20-december) compares versions operation by operation. Both runs
exceed the relative threshold of 20% on different operations. All twelve
steady-state tests on GasLib networks remain below that threshold in both
series.

### Paired comparisons between versions

The [two-thread GasLib-135 benchmark](validation/benchmarks/d14-full-networks/reemploi.md) compares two instrumented GazFlow
binaries on a shared workstation. All 29 stations are forced into bypass.
Each simulation covers 24 h, 3,533 cells and 288 accepted steps with no
rejections. Fingerprints match for sampled outputs and the final state.

![Median simulation times of 11.026 and 9.766 s with an internal target of 2 s.](../assets/temps-gaslib135.svg)

After discarding a warm-up pair, all twenty pairs favor reusing spatial
terms. Median peak resident memory increases by 1,182 KiB. Median **full
process time** falls from 11.942 to 10.655 s, including import and
serialization. When changing machines or scenarios, record the hardware,
quotas, mesh, commands, steps and outputs, then repeat measurements and
check the physical results.

A [new paired comparison](validation/benchmarks/d14-full-networks/residus-compacts-mesures.md) measures the effect of [compact residuals](validation/benchmarks/d14-full-networks/residus-compacts.md)
relative to `ff83678`. Median simulation time falls from 10.666 to 10.134 s
over twenty pairs. The difference between these medians is −5.0%. The median
of the individual paired changes is −2.58%. Fingerprints match. Absolute
times in both campaigns also reflect workstation load.

The [test of three demand peaks](validation/transient/b13/pointes/README.md) distinguishes the internal step cap,
sampling frequency and computation time. At the 1% peak, both estimators
pass the comparison at common hours. Yet hourly sampling of the fine run
misses a 139.64 kg dip in linepack. At the 10% peak, both methods stop at
noon with the benchmark floor set to 60 s.

On the quiet day, [reusing density and sound speed](validation/benchmarks/d14-full-networks/courant.md) yields a median of
10.369 s against 10.276 s for the paired reference on 21 December. All
twenty candidate runs exceed 2 s.

The [refinement check](validation/transient/b13/pointes/raffinement.md) revisits the 10% peak and separates three effects.
The internal step limits integration error, sampling frequency determines
which discrepancies are observed and cell length affects inventory. With a
requested minimum of 15 s and step doubling, caps of 300, 900 and 1,800 s
meet the hourly criteria. At 3,600 s, the mass balance error remains below
1 g while inventory differs by 11.61 kg from the 37.5 s reference. All four
runs exceed the 2 s budget. Between meshes with maximum cell lengths of
2 km and 500 m, inventory already differs by 20.61 kg before the first step.
Over the day at 75 s, inventory change differs by 1.22 kg. Check the initial
profile before attributing inventory discrepancies to time integration.

[135 protocol](validation/benchmarks/d14-full-networks/README.md) · [Previous optimizations](validation/benchmarks/d14-full-networks/optimisation-600bb6e.md) · [One or two threads](validation/benchmarks/d14-full-networks/parallele.md) · [582 benchmark](validation/benchmarks/temoin-582/README.md) · [Public benchmarks and comparison limits](validation/benchmarks/reperes-publics.md)

## From equations to code

| Phenomenon or method | Equations and conventions | Implementation |
|---|---|---|
| Inventory and hold time of an isothermal reservoir | [Reservoir model](model/11-reservoir.md) | [Calculation and threshold crossing](../../back/crates/gazflow-core/src/reservoir.rs) |
| Units, absolute pressures, volumes at reference conditions | [Conventions](model/00-conventions.md) | [Quantity types and conversions](../../back/crates/gazflow-core/src/units.rs) |
| Molar composition, density, enthalpy, derivatives and viscosity | [Gas state](model/01-gas.md) | [GERG-2008](../../back/crates/gazflow-core/src/gas/eos/gerg.rs), [tables](../../back/crates/gazflow-core/src/gas/table.rs), [viscosity](../../back/crates/gazflow-core/src/gas/transport.rs) |
| Gross and net calorific values and Wobbe index at metering conditions | [ISO 6976](model/calorific-iso6976.md) | [Molar sums and conversions](../../back/crates/gazflow-core/src/gas/calorific.rs) |
| Gas inventory and momentum in a pipe | [Steady-state and transient pipes](model/02-pipe.md) | [Squared-pressure residual](../../back/crates/gazflow-core/src/elements/pipe.rs), [friction](../../back/crates/gazflow-core/src/elements/friction.rs), [two-port balance](../../back/crates/gazflow-core/src/transient/pipe.rs) |
| Valves, check valves and regulators | [Algebraic laws](model/03-elements.md), [Cv valve](model/03-cv.md) | [Complementarity](../../back/crates/gazflow-core/src/elements/complementarity.rs), [check valve](../../back/crates/gazflow-core/src/elements/check_valve.rs), [regulator](../../back/crates/gazflow-core/src/elements/regulator.rs), [compressible Cv](../../back/crates/gazflow-core/src/elements/cv_valve.rs) |
| Compressor head, efficiency and power | [Thermodynamics](model/04-stations.md), [turbocompressor](model/turbo-gaslib.md), [reciprocating compressor](model/piston-gaslib.md), [drive](model/04a-drives.md) | [Thermodynamic closures](../../back/crates/gazflow-core/src/elements/station/thermo.rs), [turbo map](../../back/crates/gazflow-core/src/elements/station/turbo.rs), [reciprocating compressor](../../back/crates/gazflow-core/src/elements/station/piston.rs), [drives and fuel](../../back/crates/gazflow-core/src/elements/station/drive.rs) |
| Station setpoints and limits | [Network controls](model/04-station-control.md), [local law](model/station-local-law.md) | [Mode selection](../../back/crates/gazflow-core/src/elements/station/state.rs), [active equation](../../back/crates/gazflow-core/src/elements/station/law.rs), [compression and margins](../../back/crates/gazflow-core/src/elements/station/law/compression.rs) |
| Energy in pipes and at nodes | [Temperature and enthalpy](model/05-thermal.md), [transient coupling](model/05b-transient-thermal-coupling.md) | [Steady-state profile](../../back/crates/gazflow-core/src/thermal/pipe.rs), [nodal mixing](../../back/crates/gazflow-core/src/thermal/mixing.rs), [parcel heat exchange](../../back/crates/gazflow-core/src/thermal/parcel.rs), [transient energy balance](../../back/crates/gazflow-core/src/quality/transport/thermal.rs) |
| Local composition, energy delivery and gas quality fronts | [Constituent balances](model/06-quality-energy.md), [hydraulic step phases](model/06a-transient-quality-coupling.md) | [Steady-state mixing](../../back/crates/gazflow-core/src/quality/mixing.rs), [parcels](../../back/crates/gazflow-core/src/quality/batches.rs), [port transfers](../../back/crates/gazflow-core/src/quality/transport.rs), [composition prediction](../../back/crates/gazflow-core/src/transient/quality/prediction.rs), [flow coupling](../../back/crates/gazflow-core/src/transient/study/coupling.rs) |
| Residuals, derivatives, factorization and time steps | [Numerics and performance](model/07-numerics.md), [automatic differentiation](model/automatic-differentiation.md), [sparse solver](model/sparse-solver.md) | [Differentiated scalars](../../back/crates/gazflow-core/src/real.rs), [sparse algebra](../../back/crates/gazflow-core/src/linalg.rs), [Newton](../../back/crates/gazflow-core/src/steady/newton.rs), [integrator](../../back/crates/gazflow-core/src/transient/integrator.rs), [step control](../../back/crates/gazflow-core/src/transient/step_control.rs), [step size](../../back/crates/gazflow-core/src/transient/step_control/sizing.rs), [local error](../../back/crates/gazflow-core/src/transient/step_control/error.rs) |
| Nomination feasibility, exit capacity, outages | [Formulation and verdict qualification](model/08-nova.md) | [Nonlinear problem](../../back/crates/gazflow-core/src/nova/nlp.rs), [replay](../../back/crates/gazflow-core/src/nova/verify.rs), [structural proofs](../../back/crates/gazflow-core/src/nova/proof.rs), [capacity](../../back/crates/gazflow-core/src/nova/capacity.rs), [outage studies](../../back/crates/gazflow-core/src/nova/contingency.rs) |
| Controlled devices, setpoints, limits, mode selection, recycling, ramped startup and shutdown | [Controlled devices](model/10-organes-pilotes.md) | [Regulator](../../back/crates/gazflow-core/src/elements/regulator.rs), [station](../../back/crates/gazflow-core/src/elements/station/law.rs), [step control](../../back/crates/gazflow-core/src/transient/step_control.rs) |
| Parameter fitting, sensitivities and uncertainty | [Calibration](model/09-calibration.md) | [Weighted residuals and estimation](../../back/crates/gazflow-core/src/calibration.rs), [measurement operators](../../back/crates/gazflow-core/src/calibration/measurements.rs), [system sensitivities](../../back/crates/gazflow-core/src/assembly/system/calibration.rs) |
| State reconstruction from measurements | [Pipe](model/12-offline-estimation.md), [passive multiloop network](model/estimation-d02-mesh.md) | [Offline estimation](../../back/crates/gazflow-study/src/state_estimation.rs), [observability](../../back/crates/gazflow-study/src/state_estimation/mesh.rs) |
| Energy accounting over a period | [Interval metering](model/comptage-energie-e04.md) | [Offline calculation](../../scripts/comptage-e04/comptage.py) |
| Free water and methane hydrates | [Scope and uncertainties](model/hydrates-e08.md) | [Offline equilibrium](../../scripts/hydrates-e08/equilibrium.py) |
| Pig position | [Prescribed kinematics](model/pig-tracking-e02.md) | [Pig tracking](../../back/crates/gazflow-study/src/pig_tracking.rs) |

## Reproducing a result

1. Select the row in the [validation matrix](validation/README.md), read the protocol and check
   the revision, input fingerprints, prescribed conditions, quantities
   evaluated and thresholds.
2. Prepare data using the [test procedures](../testing/README.md). For the general profile, run
   `./scripts/validation.sh validation` from the repository root. For a
   specialized benchmark, follow its replay command.
3. Compare statuses, signed and absolute discrepancies, excluded cases and
   maxima against the specified thresholds. Retain failures and early stops.
4. Check generated links, tables and charts using Python 3.11 or later from
   the repository root.

```bash
python3 -B scripts/test_check_science.py
python3 -B scripts/check_science.py
```

Both commands use version-controlled reports. The [Rust settings test](../../back/crates/gazflow-core/tests/foundations.rs) and
physical replays are separate. The [update procedure](validation/coherence.md) describes these checks.
The [24 December 2026 review](relecture-2026-12-24.md) lists independent checks, corrections and
open findings. The [December 2026 audit](audit-2026-12.md) retains historical findings on
engine 0.2.

## Dated reports

[Work packages 61 to 66](../plans/calculs-61-66.md) · [Time and composition](model/raffinement61.md) · [Thermal simulation](model/demarrage61.md) · [Transport and parallel execution](model/transport63.md) · [Linepack at 23 h](validation/transient/c05/reprise62/README.md) · [GasLib comparisons](validation/transient/c05/calcul66/README.md) · [Y-shaped network and laboratory tests](validation/transient/independant66/README.md)

[Qualification of work package 60](../plans/qualification-60.md) · [Refinement and linepack on GasLib-4197](validation/transient/c05/pilotage60/README.md) · [Newton policy](model/newton60.md) · [Thermal startup](model/demarrage60.md) · [External replay controller](model/stock60.md)

[Simulation and control](../plans/calcul-pilotage-59.md) · [Time refinement](model/fenetre59.md) · [Mixture sensitivity](model/sensibilite59.md) · [Newton Auto](model/newton59.md) · [Multilayer soil](model/radial59.md) · [Commissioning](model/demarrage59.md) · [Linepack recovery](model/pilotage59.md)

[Simulation and validation on 26 December](validation/README.md#simulation-and-validation-on-26-december-2026) · [Plan for the six workstreams](../plans/calcul-validation-26.md)

### Results for 23 December 2026

The [settings for 4,197 nodes](validation/transient/c05/secteurs54/README.md) satisfy the steady-state limits for two
nominations. With [three zero-flow components closed](validation/transient/c05/isolement55/README.md), both 24 h runs
also satisfy these limits at step ends, even with [steps one quarter as long](validation/transient/c05/pas55/README.md).
By default, the solver now [solves for flow and gas composition together](validation/transient/couplage56/README.md),
which [reduces time step error](validation/transient/c05/composition56/README.md). A schedule can be [revised at 6 h](validation/planning/matin55/README.md)
after demand shifts, even [starting from an estimated state](validation/planning/estime56/README.md), under both
thermal relaxation and isothermal conditions. The [comparison with mode switches](validation/planning/regimes54/README.md) passes all checks since the introduction of [mass defect carryover](validation/planning/report55/README.md).
The studies on [rupture in a branched network](validation/transient/e06/ramifie54/README.md), [measurement reconstruction](validation/estimation54/README.md),
[hydrate-forming mixtures](validation/hydrates-e08/melanges54/README.md) and [recovery after loss of the primary](../testing/reprise54/README.md)
detail the checks and experimental limitations.
