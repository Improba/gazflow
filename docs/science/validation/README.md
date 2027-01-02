# Core v2 validation matrix

[Documentation](../../README.md) · [Scientific model](../README.md) · [Limitations](../limitations.md) · [Benchmark timings](../../performance.md)

Start by [choosing a check](#choosing-a-check) and identifying [what the evidence supports](#types-of-evidence-and-scope-of-acceptance-tests). For each case, compare the inputs, reference, tolerance and observed result. The dated reports below preserve both accepted and rejected runs.

## Work packages 109 to 112

| Check | Evidence | Result and scope |
|---|---|---|
| [109. Parcel volume storage](front109/README.md) | Matched ideal-gas reversals on a pipe, fork and diamond. Parcel integrals and independent slow-fill reference | All 76 pass the 1 kPa mean pressure checks, up from 64. One small increase in final absolute consistency error. Direct implicit Euler only. |
| [110. Acoustic grid planning](waves110/README.md) | 140 full implicit runs against linear acoustic references | The finer planned grid improves pressure, flow and inventory errors over the fine reference grid on all 28 networks with fewer cell-steps. Only 9 pass every check. Both reserved networks fail. |
| [111. Pure hydrogen viscosity](viscosity111/README.md) | 18 Betken and 12 Owuna capillary measurements | The optional corrected Muzny correlation matches all 30 within published expanded uncertainties, compared with 8 for the default. Mixtures excluded. |
| [112. Superpipe](field112/README.md) | 26 steady air profiles and 156 friction calculations including speed sensitivity | Both friction laws underpredict all ten high-Reynolds-number gradients by about 4% on average. No transient network comparison. |

## Work packages 104 to 108

| Check | Evidence | Result and scope |
|---|---|---|
| [104. Thermal composition front](front104/README.md) | 72 pipe runs and four runs on two additional geometries, against parcel integrals and the segregated slow-fill limit | Finer spatial resolution reduced the final mean gap on all three layouts. A local pressure defect of 6.21 kPa remained in the finest equal-density case. |
| [105. Full implicit waves](waves105/README.md) | Analytical travel delays and separate grid controls on 28 networks | Joint refinement reduces errors on 26 comparable graphs. The finest grid passes all screens on 8/28. Both new graphs fail exact boundary and inventory checks. One also misses the free-signal target. |
| [106. Public data inventory](data106/README.md) | Laboratory, operator and research archives | A test bench provides 5,000 measured pressures but insufficient boundary and geometry data for a GazFlow replay. |
| [107. Capillary viscosity](viscosity107/README.md) | 36 measured viscosities with expanded uncertainties | 13/18 blend predictions and 0/18 pure hydrogen predictions within the published uncertainties. |
| [108. Binary gas density](density108/README.md) | 305 vibrating-tube measurements independent of C01 | All differences are inside the printed uncertainties. Their derivation is unresolved and the largest relative discrepancy reaches 1.18%. |

## Work packages 100 to 103

| Check | Evidence | Result and scope |
|---|---|---|
| [100. Implicit wave resolution](waves100/README.md) | Analytical delays on 24 historical graphs and two new ones | At matched stage count the experimental 16 Hz stage reduces pressure errors on all 26 graphs. Only 3 pass all checks. At 8 Hz the stage increases errors on all 26. |
| [101. Thermal composition front](../model/coupling101.md) | Parcel pressure identity and two limiting filling calculations | All 1,016 steps checked. The three blends miss the segregated pressure target by the end of the finest run. The single cell approaches complete mixing. |
| [102. Storage evaluations](../model/perf102.md) | Equivalent assembly paths and [paired day simulations](benchmarks/d14-full-networks/perf102/README.md) | The two-cell control saves one evaluation in four when both local responses agree. Paired median duration falls 6.7% in relaxation and rises 1.6% in isothermal mode. |
| [103. Pressure drop alerts](experimental103/README.md) | Retrospective comparison with 816 measured nitrogen pressure drops | 25 of 128 nominal decisions disagree for the ideal tube and 2 for the separate steel benchmark. Even with steel, 8 of 14 comparable trigger times differ by more than one sample. |

## Work packages 98 and 99

Start with the [engineering relevance review](impact98.md). Keep
verification tolerances separate from operating margins. A failed
verification budget reports a discrepancy. Its importance depends on
the quantity, decision, time scale and uncertainty.

| Check | Evidence | Result and scope |
|---|---|---|
| [Newton acceptance](../model/verify98.md) | [Two new independent discrete controls](transfer98.md) and 168 previous simulations | Both controls pass. Verify improves the transformation count to 131/144 but barely changes the pressure traces and costs substantially more factorizations. |
| [Characteristic transport](acoustic99/README.md) | Reflections, asymmetric branching, antisymmetry, a matched-pipe reduction and a second implementation | All 141 signals in 97 and 534 in 78 pass for the new restricted linear solver. The original implicit solver results are unchanged. |

## Work packages 86 to 97

The [scientific review](review97.md) cross-checks the analytical solution
by local wave propagation, quantifies the limits of front measurements
and examines Newton stopping and pressure closure separately.

The [campaign protocol](../../plans/generality-86-97.md) distinguishes
consistency of the equations, convergence of the numerical solve and
agreement with an independent continuous solution. No run in this
campaign is a comparison with an instrumented operating network.

| Check | Evidence | Result and scope |
|---|---|---|
| [Numerical settings](constants86/README.md) | Source review | 128 scalar declarations and defaults traced. Unnamed literals remain outside the check. |
| [Newton](../model/scaling87.md) | Same discrete equations with two tangent policies | Refine passes 144/144 transformations compared with 73/144. Factorizations rise from 716 to 76,440. |
| [Pressure reduction](generated78/schur87.md) | Independent elimination of both end flows of each cell | All 24 Refine trajectories agree within budgets. The same 367/534 signals fail against analytical delays. |
| [Pressure jumps](front90/README.md) | Incident characteristics and separate discrete recurrence | 84 completed trials and 21 expected refusals. All 167 resolved widths exceed 125 ms. One is unresolved. [Sampling](front90/README.md#sampling-control) prevents a joint pass on 126/168 signals. |
| [Manufactured states](manufactured92/README.md) | Direct substitution and analytical forcing | All 120 local truncation checks pass. No conclusion on global order through discontinuities. |
| [Matched paths](holdout97/README.md) | Reserved analytical solution including reflected waves | All 141 signals and nine inventories improve. On the finer grid 77 signals and nine inventories still miss their limits. |
| [Constant commands](holdout97/constant-boundaries.md) | Exact interpolation identity, regression and two independent networks | Candidate passes 3,474/3,474 and 146/146 fixed pressures, but stalls at station startup and changes frozen traces. Withdrawn. |
| [Gas coupling](../model/coupling94.md) | Analytical mixture and energy checks with reversal | Density contrast alone can miss a gas change. Fresh replay corrects the tested field errors. The blend pressure lacks an independent reference. |
| [Bypass laws](../model/04-stations.md#bypass-equations-and-catalogue-conventions) | Constitutive and compatibility tests | Signed bounds, zero-flow coincidence and existing serialized names are preserved. |
| [Box assembly](../model/assembly96.md) | Serial and parallel arithmetic comparisons | Ordered scatter agrees bit for bit in the targeted checks. See [measured network times](../../performance.md). |

## Work packages 82 to 85

The [local campaign](../../plans/precision-82-85.md) keeps the production
stepping policy and all physical tolerances unchanged.

| Check | Evidence | Result and scope |
|---|---|---|
| [Grid selection](dispersion82/README.md) | Independent wave delays on five known cases and one reserved loop | All 70 free signal errors and six inventory errors decrease against both controls. Only the known loop meets every limit. |
| [Saved extrema](../../testing/transient83.md) | Constructed partial and thinned histories | Compares pressures at the same node. No estimate between accepted steps. |
| [Stage boundaries](../../architecture/stage84.md) | Software regression against the previous solver | Identical records for 25 trajectories and ten comparisons in the rapid manoeuvre study. |
| [Turbulent friction](benchmarks/d14-full-networks/friction85/README.md) | Five-update arithmetic reference and implicit differentiation | Identical values and first derivatives in 3,591 cases. The count of updates falls by 19.3% on this sweep. Network timing is measured separately. |

## Work packages 76 to 81

See the [local acceptance plan](../../plans/consolidation-76-81.md) and
[regression tests](../../testing/regression77.md). Reproducing a failed
physical check can pass a software regression test.

| Check | Evidence | Result and scope |
|---|---|---|
| [Generated networks](generated78/README.md) | Representation and similarity on 24 constructed acoustic cases | All 72 changes of orientation or name pass. At the original tolerance, 47 of 48 geometric comparisons and all 24 inverted loads exceed the absolute budgets. |
| [Tighter Newton control](generated78/tolerance.md) | Repeat with a relative tolerance of 10⁻¹⁰ | All 53 available similarity and inverted-load pairs pass. 19 pairs are unavailable. On the common subset, 273 of 406 free signals exceed 5% at both tolerances. |
| [Wave prediction](generated78/README.md#accuracy-against-the-delay-solution) | Independent analytical delay solution | All 24 cases exceed 1 g inventory error. At least one free signal exceeds 5% in every case. |
| [Five-run memory](../model/memory79.md) | Same code, two retention policies in separate processes | Normalised reports agree. Peak resident memory falls by 75.5% and 81.6% on the two trees. |
| [Rapid manoeuvres](precision80/README.md) | Numerical comparison and independent wave solution on five cases | Refining space and time together from D to E improves all 55 signals. On E, 22 exceed 5% and all five inventories exceed 1 g. |

These comparisons do not provide field validation. The wave solutions
assume an ideal, isothermal and frictionless gas without convection.

## Work packages 67 to 74

The [campaign protocol](../../plans/qualification-67-74.md) defines separate acceptance criteria.

| Comparison | Evidence | What it establishes |
|---|---|---|
| [Common history](../model/checkpoint67.md) | Replay against a fresh integration | Eligible schedules share a prefix. A moved ramp endpoint can invalidate a preceding interval. |
| [Spatial and temporal controls](../model/refinement68.md) | Five numerical solutions | A sample can remain unresolved even when a global maximum decreases. |
| [Reserved acoustic trees](holdout69/README.md) | Analytical wave propagation on two trees with two nominations | All four original inventory errors exceed 1 g. Both pulse cases exceed 5% local error. The additional grid improves every common-time signal but retains failures. |
| [Native triangle](../../plans/qualification-67-74.md#native-architecture-protocol) | Cross-platform reproduction of one code | Check pressure, standard flows, linepack and mass balance over ten full days per run. See the [independent comparison](transient/osiadacz_triangle/simone.md) for the physical discrepancies. |

**Consolidation on a loop (75).** The [six-pipe test](holdout69/transfer75.md)
keeps representation invariance separate from linearity and physical accuracy.
All four changes of representation pass. Scaling fails the default flow and
inventory budgets. One of fifteen signals exceeds 5% against the delay solution.

## Work packages 61 to 66

The [test plan](../../plans/calculs-61-66.md) specifies the criteria and the checks added after reviewing initial results.

| Test | Evidence and scope | Limitation |
|---|---|---|
| [GasLib-4197, local bins](transient/c05/calcul66/README.md#daily-runs-with-fixed-controls) | Numerical sensitivity on two nominations. At 75 s, hourly differences relative to fine bins of 2.156 and 1.064 Pa. | The initial rule does not track direction changes. Controls remain fixed for these days. |
| [GasLib-4197, time and space](transient/c05/calcul66/README.md) | With a shared start, hourly maxima reach 3.426 and 1.280 Pa. Over 300 s at 500 m, the two steps differ by less than 2.8 Pa across all nodes. | The first time refinement check exceeds 11 Pa at probes. Spatial refinement depends on the initial pressure in a pocket without storage. No 24 h qualification at 500 m. |
| [Linepack controller restart](transient/c05/reprise62/README.md) | Replay of 1590 with relaxation. Five restarts save 5,630 steps. All eight trajectories are recovered and the fine step gives −0.760 kg. | 4,785 s sequentially and 2,258 s with both confirmations running concurrently and revised transport. A single tuning schedule. |
| [Bifurcation and reversal](transient/independant66/README.md) | Analytical acoustic response. Covering propagation gives a maximum error of 3.594% and 306 steps versus 336. | Windows restricted to commands or arrivals fail. Closure timing to within 10 ms remains unresolved. |
| [Air blowdown across twenty tees](transient/independant66/laboratoire.md) | Experimental reanalysis of 24 delays with the separate E06 solver. Small-orifice discrepancies persist across reading variants. | Previously used measurements. Independent validation on an instrumented gas network remains open. |
| [Multilayer startup](../model/demarrage61.md) | Ten identical trajectories. At fixed CPU allocation, mean time of 53.112 s versus 59.451 s for the 20 s case. | The first series does not confirm the gain. Coarse-mesh rejections are retained. |
| [Transport](../model/transport63.md) and [D14](benchmarks/d14-full-networks/pool66/README.md) | Identical states on reference case 1590. On GasLib-135, all 42 trajectories reproduce work package 60. | No D14 run under 2 s. All three measured transport workflows exceed 300 s for day 1590. |

## Qualification of work package 60

| Test | Evidence and scope | Limitation |
|---|---|---|
| [Adjusted pressure with local bins](transient/c05/pilotage60/README.md#cross-check-without-new-correction) | Numerical compatibility with unchanged control. Inventory differences of −0.0418 and −0.8094 kg, pressure difference between step sizes of 3.793 Pa. | The difference relative to coarse bins still reaches 10.844 Pa. No field measurements. |
| [Local bins on 1590](transient/c05/pilotage60/README.md) | Numerical comparison. With 120 refined pipes, the maximum difference relative to fine bins is 1.874 Pa at 75 s and 1.940 Pa at 37.5 s. Time refinement difference of 3.387 Pa. | Exploratory selection on a single scenario. With 32 pipes, failure at 5.190 Pa. |
| [Inventory recovery on GasLib-4197](transient/c05/pilotage60/README.md) | Numerical replay of 1590 with relaxation. After two corrections, a difference of −0.000011 kg at 75 s confirmed from a cold start, then −0.760 kg at 37.5 s without retuning. | One scenario with an adjustable ramp at one source. No daily run under 300 s. |
| [Multilayer startup](../model/demarrage60.md) | Internal comparison with 477 cells over 20 s. With standard step growth, streaming observation preserves indicators and reduces peak memory by a factor of 54.6. Damped mode gives 137 rejections and 9,072 stages versus 311 and 9,792. | Damping changes the time grid. Run time still exceeds simulated duration. |
| [Default Newton policy](../model/newton60.md) | Internal comparison on GasLib-135. Across four configurations, all 80 pairs reproduce reference outputs. Median gains range from 13.27 to 14.81%. | No run under 2 s. Stations are forced into bypass. Acceleration excludes mixture transport. |

## Simulation and control on 27 December 2026

| Test | Evidence and scope | Limitation |
|---|---|---|
| [1590 pressures with relaxation](transient/c05/fenetre59/README.md) | 3.561 Pa between 75 and 37.5 s across 100,728 pressures with bin width 0.001. Four restarts and three widths compared. | Up to 10.866 Pa when reducing width by another factor of ten. Peaks between outputs remain to be studied. |
| [Thermal startup](../model/demarrage59.md) | Initial acoustic response and balances up to 20 s. 47 steps from coupled steady state and 1,321 steps from the isothermal state. | Two different initial states. Abrupt startup here requires 477 cells. |
| [Newton Auto](../model/newton59.md) | Identical trajectories with a fixed estimator. Median paired gain of 12.74 to 16.58% on GasLib-135. | Shared workstation, stations bypassed. Calculations with transport excluded. |
| [Linepack control](planning/stock59/README.md) | Analytical integral and double replay. The 5 s check rejects the 1.731 kg discrepancy in the Euler counterexample. | The two-source case does not qualify GasLib-4197 settings. |
| [Radial conduction](../model/radial59.md) | Independent reference with fixed forcing, observed orders of 2.005 to 2.024. Balances and restart with compression and reversal. | Fallback for stiff modes is first order. Overall network order remains open. |
| [Allocation and revision](../model/pilotage59.md) | Analytical allocation, saturation, power-limited stations and fuel, frozen prefix | Local search with constraints at computed times. No guarantee of global optimality. |

[Science documentation](../README.md) · [Model limitations](../limitations.md) · [Graphical comparison with SIMONE](../README.md#comparisons-with-simone)

See the [protocol for public series and predetermined cases](series/README.md) to compare pressures, flows, inventories and decisions on a frozen grid.

[Check consistency of results and code](coherence.md) · [Scope of SIMONE comparisons](benchmarks/reperes-publics.md)

**22 December tests.** The [standalone vessel](transient/e06/cuve/etude/README.md) adds a crossing-time check
to 10⁻⁷ in reduced time over 36 numerical comparisons. [Acoustic returns](transient/e06/retours47/README.md)
remain exploratory. [Service after fallback](transient/regulation47/README.md) covers two synthetic situations.
[Secondary balances](../../testing/surveillance47/README.md) and [forecast tests](../../testing/prevoir47.md) retain the previous alarm and
forecast criteria.

**Heat transfer.** The [symmetric pipe case](transient/paroi53/README.md) preserves 300 K and 0 J net
for the gas. [Finite heat transfer in a vessel](transient/e06/cuve/echange53/README.md) is compared with 96 readings
using three conductances per vessel. [Local convection on twenty branches](transient/e06/branches53/README.md)
gives 24 times outside the margin and does not qualify R21.

**Pipe storage, 25 December 2026.** The default transient law changed to
[thermal relaxation](../model/02-pipe.md#thermal-relaxation-storage). Reports recomputed with it show both new and previous
values. These include [C03](transient/c03/README.md), [C04](transient/c04-delivery/README.md), [couplage56](transient/couplage56/README.md), [B02](transient/b02-c5-pressure-slope.md), [B03](transient/b03-c4-station-restart.md), [B04](transient/b04-conditional-events.md),
as well as [matin55](planning/matin55/README.md) and [estime56](planning/estime56/README.md), where closing inventory is now assessed
at reference temperature and by its economic impact. Reports whose tests
specify `pipe_storage: isothermal` (isothermal analytical references) remain
unchanged. Other transient results published before this date used isothermal
storage and have not been recomputed. These include GasLib-135 and GasLib-4197
days, TRR154 networks, the Osiadacz triangle and other planning reports.
Each affected report carries a dated note. Another measured difference on
day 2476 of GasLib-4197 at 300 s was an hourly linepack trough of −163,620 kg
versus −164,439 kg, final linepack −1,161 kg from the start versus −2.5 kg,
and 316 steps versus 324, with no violations ([composition56](transient/c05/composition56/README.md)).

## Simulation and validation on 27 December 2026

The [verification plan](../../plans/calcul-validation-27.md) retains the thresholds from previous campaigns.

| Area | Type of evidence | Scope |
|---|---|---|
| [C4 and C5](transient/b13/README.md#switching-replay-on-27-december-2026) | Numerical refinement, mode changes and comparison of two estimators | On C4, all four variants meet the four-rejection budget. Switch timing remains uncertain. |
| [Fixed-flow transport](../model/transport58.md) | Predetermined front, molar balance, recycling and reversal | Mixing check on prescribed trajectories without measuring physical diffusion. |
| [GasLib-4197 inventory recovery](transient/c05/stock58/README.md) | Four reference cases and six adjustments at 300 s, comparison of prefixes, limits and balances | All four adjusted days recover inventory to within 25 g. No extrapolation to a different grid or unknown schedule. |
| [GasLib-4197 pressures](transient/c05/convergence58/README.md) | Analytical pocket and sixteen numerical days with fixed controls | Both discrepancies decrease in all four series. The maximum for the last pair remains 20.731 Pa with relaxation on 1590. |
| [Newton](../model/newton58.md) | Internal comparison and twenty pairs per estimator on D14 | Samples match for each estimator. Prediction reduces paired median time by 13.37% with step doubling and 13.03% with the embedded estimator on the workstation tested. |
| [Multilayer soil](../model/radial58.md) | Balance for each layer, closed case and synthetic coupled network | Profiles remain attached to cells during parcel passage and flow reversal. |

## Simulation and validation on 26 December 2026

Results supplement the [plan for the six workstreams](../../plans/calcul-validation-26.md).
Use case acceptance criteria remain unchanged.

| Area | Type of evidence | Conclusions |
|---|---|---|
| [S1, discontinuities](../model/ruptures57.md) | Exact integral of prescribed flow, balances and switching tests | Injected mass verified at the first step change and switches located numerically in constructed cases. |
| [S2, controlled days](transient/c05/relaxation57/README.md) | Two revisions, two GasLib nominations, two laws and four grids, identical starts verified | All 32 days meet observed limits and mass balance requirements. With the corrected engine, only isothermal 2476 passes both decrease criteria. Timing and recovery targets fail. |
| [S3, Newton and TR-BDF2](../model/newton57.md) | Local density reference, refinement and cost on D14 | The storage law context determines when computed values can be reused. Shared-workstation measurements remain exploratory. |
| [S4, radial diffusion](transient/radial57/README.md) | Independent continuous reference and [Leeds laboratory](transient/radial57/leeds.md) | Layer balances and discrepancies relative to measured temperatures on the water test rig answer different questions. |
| [S5, adaptation](../model/adaptation57.md) | Analytical front and comparison across grids at common times | A finer mesh can degrade flow accuracy if the time step stays unchanged. |
| [S6, pressure margins](planning/fiabilite57/README.md) | Predetermined cases and offline study | The envelope covers only the parameters, models, times and meshes studied. |

## Generalizing a correction

A network-specific observation starts an investigation. Before treating
a correction as established, require both a general property and evidence
from other independent networks.

1. State the equations, physical domain and measurable consequence. Give
   a counterexample that would refute the claim.
2. Keep the original failure and test it separately as a regression.
   Commit the independent inputs or generator and criteria before evaluating
   them. Change topology, scales, loads or physical regimes as appropriate.
   A renamed, rescaled or reoriented copy tests a useful invariant but does
   not establish transfer to another network.
3. Use a reference independent of the correction, such as a conservation
   identity, a manufactured solution or reserved measurements. Check
   numerical accuracy and robustness separately. Keep every failure,
   interruption, missing pair and unresolved interval in the denominator.
4. State exactly where the property held. If a failure suggests a new
   design, that case becomes development data. Use new independent
   networks for the next qualification. A synthetic verification supports
   only the stated property, not general industrial validation.

Select the networks to cover the regimes affected by shared code. In
the [constant-command experiment](holdout97/constant-boundaries.md),
two passive networks supported exact interpolation while a station
startup failed. Passing a local invariant cannot override such a
regression. Include independent active regimes when claiming transfer
to equipment switching.

## Choosing a check

| Subject | Tests and results |
|---|---|
| Replacement decisions | [Results and counterexamples](../../plans/essais-reprise.md) · [Review of the six workstreams](../../plans/six-chantiers.md) |
| Fallback and recovery | [Delays over 24 s](transient/regulation49/README.md) · [Loss of the local journal](../../testing/reprise49/README.md) · [Midnight decisions with late measurements](planning/replan49/README.md) |
| Wave in an isolated tube | [Solution and balances](transient/e06/tube49/README.md) · [816 measurements](transient/e06/tube49/mesures/README.md) · [Friction and wall](transient/e06/tube49/paroi/README.md) |
| Import, regulation and autonomy | [Minimum pressures and traceability](nominations/gaslib39/README.md) · [Pipe and reservoir](transient/manoeuvres40/README.md) · [Valve control](transient/regulation42/README.md) · [Time available before the first return](transient/regulation46/README.md) |
| Restart and compression cost | [Midnight restart](planning/replan42/README.md) · [Active compression](planning/actif40/README.md) |
| Run time and reproducibility | [Modified GasLib-4197](transient/c05/echelle40/README.md) · [Check mixing fronts](transient/c05/colonnes45/README.md) · [Cost by solver stage](transient/c05/profil46/README.md) · [Reproducibility with two and four threads](transient/c05/stabilite46/README.md) |
| Forecasting, measurements and gas losses | [March and April 2022 holdout](../../testing/prevoir46.md) · [Downstream balance](../../testing/surveillance42/README.md) · [False alarms and hidden losses](../../testing/surveillance45/README.md) · [Balance interruptions](../../testing/surveillance46/README.md) |
| First waves and damping | [First wave at the junction](transient/e06/te46/README.md) · [Measurements at both ends after reflection](transient/e06/ondes45/moteur/README.md) · [Viscous and thermal losses on two air networks](transient/e06/ondes46/README.md) |
| Blowdown, heat exchange and phase change | [Branched blowdown](transient/e06/rupture40/README.md) · [Convection in pulsating flow](transient/e06/detente/experience42/README.md) · [Steel wall](transient/e06/detente/thermique40/README.md) · [Dissociation and dew point](hydrates-e08/validation40/README.md) |

## Types of evidence and scope of acceptance tests

Use this table with each report. Distinguish the origin of the network, the applied forcing and the reference quantity. Each test retains the thresholds of its announced protocol.

| Acceptance test | Type of evidence | Result and scope | What remains to be established |
|---|---|---|---|
| B14 · [Accuracy on the 11 network](transient/b14/precision50/README.md) | Three controls at two tolerances, two runs | Nominal and peak with dual support accepted. Pressure support alone falls short by 26,544 Pa. | Other initial conditions and operating states |
| R08 · [Steady-state mixing](transient/c05/melange50/README.md) | Sixteen pressures at fixed nomination, six historical rejections | Single-inlet fallback solves all 16 states. Fifteen meet study limits at startup. | Actual composition in nearly stagnant zones |
| R08 · [Days on the 4197 network without reverse flow](transient/c05/isolement55/README.md) | Two hot nominations, published bounds, 24 h | No violation at 320 and 317 step ends. With original coupling (one-step lag), inventory recovered to within 1 kg and run time under five minutes. With [default coupling](transient/c05/composition56/README.md), inventory differs by 5.3 kg (1590) and 2.5 kg (2476) at 300 s and day 2476 goes from 188 to 483 s. These calculations used isothermal storage. With thermal relaxation, the default since 25 December 2026, day 2476 at 300 s ends −1,161 kg from the start in 316 steps without violations ([note](transient/c05/composition56/README.md#what-this-costs)). | Synthetic demand, noncompliant CDF controls in 79 groups |
| R08 · [150 and 75 s steps on the 4197 network](transient/c05/pas55/README.md) | Same days, criterion written before calculation | No violation on any of the three grids. Pressure discrepancy between grids at most 210 Pa. | Time convergence unproven on 2476, extrema between steps |
| R04 and R08 · [Joint composition and flow solution](transient/couplage56/README.md) | Three exact solutions on one pipe, four time steps | Second order with thermal model, at most 3 Pa discrepancy under isothermal conditions over 42.9 bar. No oscillation after switching to 100% hydrogen. | One pipe, ideal gas, no measurements |
| R08 · [Predicted composition on the 4197 network](transient/c05/composition56/README.md) | Four grids, two couplings, criterion written before calculation | RMS discrepancy between grids from 1.64 to 0.13 Pa and from 0.90 to 0.13 Pa, excluding frozen nodes. | Valve-isolated sections, incomplete comparison at 37.5 s, thermal effects |
| R08 · [Transfer to the 4197 network](transient/c05/nomination50/README.md) | Three nominations selected before calculation | After continuation, 6, 2 and 19 violations at constant settings. New setpoint on 1590 and inventory restored to within 1 kg on the modified network. | Original limits and published decisions |
| R11 and R13 · [Mass defect carryover](planning/report55/README.md) | Two schedules, 100 and 90 s grids, criterion written before modification | Day 2 defect from 103.74 to 0.85 µg, threshold unchanged. Identical choices on both grids. | Day 1 and decision not recomputed, fictitious prices and demand |
| R11 · [Decision at 6 h](planning/matin55/README.md) | Three sequences, frozen history, choice recorded before outcome, final inventory adjusted to reference temperature, closing value at stake below decision margin | With thermal relaxation (25 December 2026), “shift” selected and confirmed for all three tariffs. Closing value at stake at most 10.4% of the margin. Byte-identical restart. Isothermal choice still accepted. | State at 6 h assumed known, same model for forecast and outcome, relaxation incomplete at midnight, closing criterion amended after first recalculation |
| R11 · [Decision at 6 h from an estimated state](planning/estime56/README.md) | Two estimates, with and without customer reading | With thermal relaxation, unchanged choice for all three tariffs, zero regret. Inventory error at 6 h of +109 kg with reading, −4,321 kg without. | Same model for true state and estimation, outcomes already known |
| R11 and R13 · [Decision and outcome](planning/replan50/README.md) | Forecasts followed by calculation at half step | First profile confirms three choices. Second profile takes 578 steps instead of 576 even after [balance correction](planning/bilan52/README.md). Ranking discarded. | Independent measurements, new decisions during the day |
| C12 · [Integrated correction](planning/newton50/README.md) | Two integrators, check valve and regulator, mode switches | Maximum cumulative defect improved on eight runs with tighter tolerances, one extra factorization on one run | Scope for other controls and cost at identical load |
| R15 · [Backup](../../testing/reprise50/README.md) | 24 actions backed up and 38 exported | 30 identical receipts after restart, 9 negative tests and [4 interruptions](../../testing/reprise50/interruption.md) | Loss of primary before marker and cross-site failover |
| R21 · [Twenty branches](transient/e06/branches50/README.md) | 17% threshold, three grids | 13 delays out of 24 at 0.80 and [12 at 0.62](transient/e06/branches51/README.md) under adiabatic conditions | Measured opening and pressure and temperature series |
| R23 · [Mixture dissociation](hydrates-e08/melanges50/README.md) | 48 experimental equilibria including 43 comparable points | Mean absolute discrepancies of 0.361 and 0.189 K for the two series. 48 E08 rejections. | Prescription for other mixtures and actual dew point |
| R05 · [Measurement and reduction delays](transient/regulation49/README.md) | 33 trajectories and analytical check | Service at 24 s in 22 of 28 scenarios. In A, the margin at 16 s is insufficient with fallback alone delayed by 400 ms. | Real actuator and delays between grid values |
| R15 · [Journal loss](../../testing/reprise49/README.md) | Copy during handover, restoration and replay | One pending acknowledgment among 12 receipts. Full replay recovers 30 unique receipts if subsequent inputs remain accessible. | Second site, retention and full-scale catch-up cost |
| R21 · [Ideal tube](transient/e06/tube49/README.md) | Inventory check on each side and [pressure measurements](transient/e06/tube49/mesures/README.md) | 36 balances. Across 189 points after theoretical return, mean absolute error of 10.13 bar. | Command excludes friction and thermal effects |
| R21 · [Real nitrogen and steel](transient/e06/tube49/paroi/README.md) | 11 simulations, 16 sensors, 51 times per sensor | With 2,048 cells and 32 layers, mean absolute error of 0.332 bar over 816 points and 0.464 bar over the 189 after theoretical return. | Independent repeats, progressive opening and branched network |
| R01 · [GasLib-39](nominations/gaslib39/README.md) | Bound interpretation and ten nominations | Nodal floor of 25 bar absolute governs six components | Producer convention |
| R02, R06 · [Migration](../../testing/passation40/rejeu.md) | Authenticated replay before and after adding margins | 864 published states preserved, two controlled rejections | Handover to another engineer |
| R03 · [Closure](transient/r03-web/raffinement/README.md) | Linearized solution and CLI | The 64-cell test remains rejected, the three new meshes meet numerical thresholds | Insufficient pressure and front return |
| R08 · [Sector 110](transient/c05/repair/README.md) | Graph and local hydraulics | Three reachability corrections, 51 local cases | Full network with modified decisions |
| R09, R11 · [GasLib-582](planning/decision38/README.md) | Fictitious price schedule, active compression, external mass check | Two opposite decisions confirmed with tighter Newton tolerances at 150 s | Optimum and actual costs |
| R11 · [Seven injections](transient/b13/pointes/campagne/stock/pilotage/README.md) | Continuous replay, bound checks and [local refinement](transient/b13/pointes/campagne/stock/grilles.md) | Seven midnights within 350 kg of the start | Nonperiodic state, 29 stations bypassed |
| R12 · [Timestamped inventory](series/h2-simnet-transfert/stock-horodate/README.md) | Synthetic profile and hidden ground truth | 140 of 144 intervals in degraded mode | Instantaneous flow and transfer to other series |
| R14 · [Inventories](../../testing/r14-inventaires.md) | Twelve control trajectories | 6/9, one false alarm, maximum delay 240 s | 120 s threshold and overall accuracy |
| R17 · [Delft](racleur-e02/README.md) | Graphical reading of passage times in air | 1.48 s late with upstream density | Friction and variable speed |
| R19 · [Foothills](comptage-e04/foothills/README.md) | Public operator report | 16 days consistent with rounding | Instrument independence |
| R20 · [Cascaded pressure regulators](distribution/e05/cascade/README.md) | Steady-state loop and independent solution | Saturation, reinforcement and flow reversal verified | Equipment dynamics |
| R21 · [Groves](transient/e06/detente/groves/README.md) | Reduced analytical profile and graphical readings | 53 points for methane and argon | Raw pressures, timing and rupture |
| R23 · [Semenov](hydrates-e08/semenov/README.md) | External comparison on methane and water | Six of twelve points bracketed, maximum of 0.139 K | Independent dew point, pressure and mixture |
| R01, R02 · [Study files](demo/README.md) | Replay and comparison of software paths | Inputs, controls, summaries and deliverables from cold starts | Reopening reveals nothing about physical error |
| R03 · [C5](transient/b02-c5-pressure-slope.md), [C4](transient/b03-c4-station-restart.md), [thresholds](transient/b04-conditional-events.md) | Convergence across discretizations, constructed cases | Switch times, flows and pressures, diagnostics for unresolved intervals | Grids share the same laws and code |
| R03 · [Isolated pipe](transient/ondes/suivi/commande.md) | Six threshold studies and sixteen shifted trajectories | Maximum pressure discrepancy 5.86 Pa for a tolerance of 12.5 Pa. Maximum ratios 0.507 and 0.420 on the two benchmarks. | One front tracked. Historical TR-BDF2 acceptance test remains rejected. |
| R03 · [Triangle and SIMONE curves](transient/osiadacz_triangle/simone.md) | Graphical readings of seven series | Check 49 times per series, changes in grid, friction law and gas parameters. | Partial V4. Exact closures and SIMONE run time unknown. |
| B14 · [Refinement on the 11 network](transient/b14/maillage11.md) | Three controls, six grids and two processes | 18 days accepted, maximum pressure difference of 13.43 Pa between extreme grids | Synthetic controls with ideal gas, no bound between times |
| C01 · [GERG identities](cases/gerg-nist-grid/README.md#speed-of-sound-and-constant-enthalpy-expansion) | Derivatives and inversions across 294 states | Maximum discrepancy of 1.26 × 10⁻⁸ K/MPa at ±1,000 Pa | Internal check of the same equation of state |
| C01 · [H₂ expansion](h2-binary-thermophysics/detente-h2/README.md) | Independent measurements by Zhang et al. | Correct sign in 84 cases, 19 discrepancies beyond standard uncertainty | Local coefficient for pure gas, no extrapolation to mixtures |
| E08 · [Bukacek dew point](hydrates-e08/rosee/bukacek/README.md) | Two publications, 28 measurements | 22 concentrations in range, 21 bracketed inversions | Lower limit of 288.706 K excludes the entire R23 range |
| B13 · [Direct state reuse](transient/b13/pointes/campagne/cli.md#check-the-direct-mode-with-exact-cache) | Four direct cases and one table check on 135 nodes | Compare each JSON output with the same mode, excluding run identifier. |
| R08 · [Factorization reuse](transient/c05/lu42/README.md) | Two transport snapshots, ten pairs | Same output state, median gains of 16.5% and 22.8% for transport alone. |
| R08 · [4,197 nodes and resupply](transient/c05/pilotage42/README.md) | Continuous daily replay with modified limits | Final inventory at +2.10 kg. The original 38 caps and one flow limit remain violated. |
| R11 and R13 · [Late measurements](planning/replan49/README.md) | Two uncertain setpoints, disturbed withdrawal, 18 h archive | Two pressures and one flow give midnight inventory errors of 10.48 and 65.29 kg. Both references remain simulated. | Independent parameters and grid, operating measurements |
| C12 · [Final Newton correction](planning/replan49/README.md) | Historical copy, mode comparison and balance checks | On E, 1,512 steps without a mode change relative to C. Independent absolute defect at 48 h below 3.30 × 10⁻⁸ kg for both forecasts and their outcomes. | Other networks and tolerances, device switching, overhead at identical load |
| R11 and R13 · [Day 2 restart](planning/replan42/README.md) | Three pressures and one reconstructed control, two day 2 options | [GERG cache](planning/cache42/README.md), byte-level check of 72 reconstructed steps and both 576-step series. |
| R12 · [ODRÉ](../../testing/prevoir42.md) | Two periods, two models, 40,992 forecasts issued | In the second period, three of 28 cases meet all criteria. None passes with missing measurements. |
| R14 and R15 · [Transmission and inventory](../../testing/surveillance42/README.md) | Seven scenarios and three launches per scenario | Three of four losses located with backup inventories. Shared bias, missed loss and late transmission remain possible. |
| R03 and R05 · [Vessel regulation](transient/regulation42/README.md) | Two tests on three grids with a method-of-characteristics reference | Sustaining peak demand leads to rejection. The last step served does not bound contact time. |
| R21 · [Temperatures and convection](transient/e06/detente/experience42/README.md) | Two nitrogen grids and separate comparison with pulsating air | Mean absolute discrepancy of 14.01 K for nitrogen with steel and an instantaneous probe at 2,048 cells. |
| R23 · [Dew point](hydrates-e08/rosee42/README.md) | Two water-methane equilibria followed by mixture tests | Substitution can reverse the decision. Retain the supplied dew point and exclusions. |
| B13 · [Local engine before direct caching](transient/b13/pointes/campagne/cli.md) | 4 direct runs and 16 with a table, same executable | Maximum hourly discrepancy below 0.004 Pa and 0.16 kg. [Eight variants](transient/b13/pointes/campagne/consigne.md) including one interrupted. |
| B13 · [Four ramps, 28 calculations](transient/b13/pointes/campagne/README.md) | 24 common times, references at 150 and 75 s | Hourly checks passed. [Minimum linepack](transient/b13/pointes/minima.md) also depends on the times selected. |
| B13 · [Compact residuals on the 135 network](benchmarks/d14-full-networks/residus-compacts-mesures.md) | 20 two-thread pairs after warm-up against `ff83678` | Medians of 10.666 then 10.134 s, gain in 15 pairs | Stations forced into bypass, 2 s target open |
| B13 · [Peaks on 135 nodes](transient/b13/pointes/README.md) | 3 amplitudes, 2 caps, 2 estimators | At 1%, a dip of 139.64 kg between readings. At 10%, stop at noon at the 60 s floor | No change of default method |
| B04 · [Restart after a jump](transient/b04-conditional-events.md#restart-after-a-jump) | Crossing over 9.5 s after Euler | Calculation ends with unresolved interval, 1 s tolerance unattainable |
| B13 · [Refinement at 10%](transient/b13/pointes/raffinement.md) | 24 then 576 common times for fixed steps, three meshes | At fixed spatial grid, inventory difference of 8.49 kg at 1,800 s and 11.61 kg at 3,600 s relative to 37.5 s. Balance defect below 1 g in both cases |
| B13 · [Inverse Courant bound](benchmarks/d14-full-networks/courant.md) | 20 pairs after warm-up without per-phase timing | Medians of 10.276 and 10.369 s, identical fingerprints, 2 s budget exceeded |
| B13 · [20 December measurements](benchmarks/d14-full-networks/bilan-20-decembre.md) | 24 h on the 135 network with two threads, maximum step of 300 s | Median of 9.858 s, 0/5 under 2 s. Two failures of relative GitHub check No. 135 on different operations | Absolute target and timing stability require separate checks |
| B13 · [Reuse on the 135 network](benchmarks/d14-full-networks/reemploi.md) | 20 two-thread pairs after warm-up | Medians of 11.026 then 9.766 s, unchanged fingerprints | Shared workstation, 2 s target open, no comparable SIMONE timing |
| R21 · [Expansion startup](transient/e06/detente/amorcage/raffinement-heos.md) | Comparison with a similarity solution on four meshes | At 2,048 cells, maximum over accepted states from 41,879 to 198 Pa but mean error at 2 bar from 21.33 to 34.95 µs | Frictionless, variant discarded for crossing times |
| R21 · [Two air blowdowns](transient/e06/cuve/README.md) | Figure 4 of Dutton and Coverdill, two vessels and two necks | Rapid blowdown intersects 46/48 uncertainty rectangles under adiabatic conditions. Slow blowdown intersects 34/48 under isothermal conditions | Graphical readings. No pipe coupling or accident qualification |
| R12 · [Hourly ODRÉ forecast](../../testing/forecast-d03/variation-odre.md) | 72,480 pairs, five series and two hypothetical delays | MAE reduced in 5/10 cases, at peak in 1/10 | Retrospective review, method unchanged |
| R12 · [Three days and five D02 draws](../../testing/observation-prevision-r12.md) | Hidden pressure and periodic forecast | Maximum of 140.91 Pa with protection versus 376.56 Pa initially. D04 processes 188 windows | Synthetic case, zero D03 coverage on the atypical day |
| R12 · [Two dynamic loops](series/d02-dynamic/README.md) | Hidden pressure and flow, 282 common times | Snapshot mean absolute errors of 246 Pa and 0.0314 kg/s versus 1,645 Pa and 0.2355 kg/s with persistence | Passive synthetic network, wide intervals |
| R12 · [H₂-SimNet transfer](series/h2-simnet-transfert/README.md) | G3 flow hidden over an entire realization | Mean error of 0.04043 kg/s over 22,223 times, maximum of 1.173 kg/s | Exceeds 0.5 kg/s cap, no real-network validation |
| R03, R05 · [Regulation and vessel](transient/manoeuvres40/README.md) | Three grids and method-of-characteristics reference | 68 kg served after reduction at 5 s | Sustained peak rejected, idealized components |
| R04, R09, R11 · [Compression over 48 h](planning/actif40/README.md) | 129 outputs and 1,152 steps per schedule | Two increases save 150.967 kg of fuel | Simulated tariff, fixed calorific value |
| R08 · [Modified network](transient/c05/echelle40/README.md) | 4,292 cells, balance and pipe audit | Sectors 28 and 110 supplied under modified controls | 39 differences from original values after control adjustment. Two pressures too low by 4 h 25 under modified limits |
| R12 to R15 · [Integrated cycle](../../testing/surveillance40.md) | Thirty minutes of synthetic operation | Two alerts received for four losses with a mirror and independent meter | Shared bias indistinguishable from loss in the countertest |
| R23 · [Dissociation and dew point](hydrates-e08/validation40/README.md) | 37 pure methane pairs and two dew point checks | 22 compatible out of 22 in scope | Dew point differences of 4.11 and 4.43 K |
| R21 · [Steel wall](transient/e06/detente/thermique40/README.md) | 55 sensor-threshold pairs | 42 crossings, mean absolute error of 0.352 ms and 13 absences reproduced | First transit, same test |
| R21 · [Both sides of the break](transient/e06/rupture40/README.md) | Analytical reflection and research branch | At 449.36 ms on the fine grid, 7.224 kg discharged neglecting friction | Ideal gas, no measurements on the branched network |
| R21 · [Real-gas friction](transient/e06/detente/paroi_reelle/README.md) | 42 comparable delays at 5.13 MPa | With HEOS, mean error from 2.339 to 0.994 ms | Predicted 15 bar drop at PT213 absent from the measurement window |
| R08 · [Connected chain](transient/replication/interconnexion.md) | 16, 256 and 1,049 cells in series, final or hourly output | 6/6 then replay, synthetic frictionless network. |
| R08 · [Replication](transient/replication/README.md) | Analytical field on 2 to 4,224 nodes | 48/48 after correction, maximum per-step defect of 6.7812 × 10⁻⁹ kg with unchanged thresholds and scales | Isolated patterns, no active meshed network |
| R08 · [N12 controls](../../../scripts/r08-4197/transit.md) and [cuts](../../../scripts/r08-4197/structural.md) | Steady-state study on 4,197 nodes | Distinguish study controls from prescribed decisions. | Violations persist. Regulators 28 and 110 rule out strict selection. |
| R08 · [Eight sectors](../../../scripts/r08-4197/sectors.md) | Steady-state restarts on GasLib-4197 | 428 pressure violations corrected across eight sectors. Violations remain at 545 nodes and 1,570 pipes. | No qualified delivery day. |
| R08 · [Restarts after isolation](../../../scripts/r08-4197/chain.md) | Cumulative steady-state controls | 400 nodes and 1,201 pipes still outside pressure limits. Two exclusions for changes of reference. | Some reverse flows worsen. No 24 h validation. |
| R21 · [Ideal expansion](transient/e06/detente/README.md) and [real gas](transient/e06/detente/gaz_reel.md) | First crossing of five thresholds on five nitrogen sensors | Compare observed times with two quadratures of the isentropic solution. | Standalone study. No extension of subsonic scope. |
| R21 · [Nitrogen measurements](transient/e06/azote/README.md) | SINTEF workbook inventory, test 11 | 52 channels, 15 time axes and 400 times common to internal fluid pressures and temperatures. | Data metrology without rupture calculation validation. |
| R03 · [Shifted waves](transient/ondes/README.md) | Separate method-of-characteristics test without engine changes | Sixteen compliant balances, convergence too slow for two quantities at first frictionless refinement | R03 remains rejected. No validation of junctions or production method |
| R03 · [B05](transient/b05/README.md) | Second code, distinct discretizations and solvers | Passive TRR154 11 over 24 h, maximum pressure differences between codes of 62.36, 15.58 then 3.90 Pa. The unmodified 40 falls outside the domain. The raised-pressure reference is a separate study | Shared isothermal assumptions and stations reduced to junctions. No field pressures |
| R04 · [Stations](stations/b06.md) | Balance identities and predetermined local limits | Inlet and outlet flows, fuel, feasibility, minima even outside output times | A day with active equipment compared with independent observations is still needed |
| R05 · [Reservoir](transient/b07-reservoir.md) | Analytical solution | Mass and crossing time at 3,600 s under constant flows | Storage law, heat transfer and network coupling require separate validation |
| R06 · [ODRÉ](../../testing/corpus/synthetic/odre/README.md), [campaigns](../../testing/campaigns-b11.md) | Transformed public demand, constructed references and regression tests | Load scaled to a fictitious pipe, extrema, balances and restart | ODRÉ provides neither local pressure nor an instrumented trajectory here |
| R07 · [GERG](h2-binary-thermophysics/README.md) | Another code for the same model | GazFlow and NIST implementation over 400 states | Numerical agreement can coexist with model bias |
| R03, R04 · [Active train](transient/b14/manoeuvres.md) | Independent local laws, conservation and refinement | Seven complete operations. Action at 113.101934 s with 125 m cells and a 1 s cap | Six intervals unresolved to within 0.4 s. No independent measurement of the entire trajectory |
| R03 · [Short fronts and C1](transient/b14/regularite.md) | Linearized analytical wave and steady plateaus | Pressure overshoot of 10.26% at 20 cells and 0.40% at 24. Adaptive C1 reaches 14,400 s at 200 and 125 m | Smoothing broadens the front. Incomplete C1 prefixes at 500, 400 and 250 m |
| R07 · [CH₄/H₂](h2-binary-thermophysics/README.md) | Laboratory | GERG discrepancy exceeds expanded measurement uncertainty for 62/391 densities, all between 12.006 and 19.940 MPa, and 7/9 sound speeds at 300 K | Previously analyzed sample. These points qualify neither all mixtures nor a new correction fitted to them |
| R07, R08 · [C02 transport](transient/c02-quality-memory/README.md) | Mass-coordinate solution and independent remapping calculation | Front in the 97th interval with and without merging. Remapping at 24 cells fails on shape and timing | Per-pipe capacity, no run time guarantee on 4,197 nodes |
| R07 · [C03 thermal model](transient/c03/README.md) | Independent RK4 circuit and step convergence | Maximum temperature difference over three days of 0.053456 K at 600 s and 0.003544 K at 150 s | Synthetic parameters. Gas and soil use average heat capacities |
| R07 · [C04 deliveries](transient/c04-delivery/README.md) | Analytical mixing followed by independent transport driven by simulated flows | 138,496,578.095 J for two injections, then reversal and setpoint change over 24 Euler steps with restart at 24 s. Maximum difference of 9.095 × 10⁻¹³ mol and combined thermal defect of 2.620 × 10⁻⁵ J | Transport can be checked conditional on flows. No comparison of maneuver hydraulics with another simulation |
| R09 · [Choice and replay](nominations/c07/README.md) | Exhaustive enumeration on small cases and hydraulic verifier | Cost of 12 found in one trial versus 15 in native order. Rejections for a closed valve and a power limit. Three replays on 11 and 40 | Ranking cannot certify optimality. The 76 pairs for `mild_618` do not establish infeasibility |
| R09 · [GasLib-582](nominations/c07/README.md#verified-point-on-gaslib-582) | Hydraulic replay, analytical solution on six islands and independent XML check | `cold_3104` at 100%. 381.40867278 kg/s delivered, zero flow on islands. Balance verified over 582 nodes, 609 arcs and 160 boundaries | 568 nodes solved numerically. Five stations stopped. No continuous optimum or compression validation in this case |
| R10 · [Capacity and reinforcement](nominations/c08/README.md) | Analytical cut, hydraulic replay and public bounds | 8 kg/s then 11 kg/s on the graph, 5 or 3 then 5 or 6 under N-1. Worst-case unmet demand in year 5 of 4 then 2 kg/s | One passive inlet and outlet. The upper bound alone cannot guarantee pressure |
| R09 · [Transport cost](transient/c09/README.md) | Independent spreadsheet and conservation check | 28 values, two deliveries, two suppliers, fuel and losses. Total of €169.80 including €66.04 of inventory | Analytical allocation rule at supplied prices, no tariff validation |
| R11 · [C10 plan](../../testing/transport-plan-c10.md) | Two days of 25 h then 24 h, supplied price assumptions | Future receipt rejected, past frozen, check of 88,200 kg, €3 in additional charges and share of cost allocated to synthetic delivery | Long-horizon forecast outside D03 statistical qualification. Cost excluded when starting from supplied state. |
| R11 · [Multiperiod optimization](planning/c11.md) | Independent integer enumeration and synthetic hydraulic replay | Six admissible plans out of 64, optimal reduced cost 5. Two detailed reviews with identical delivery and history, costs of €960 then €882 and higher final inventory for the guided plan | Scope limited to two-source reference and declared menus. A day on an instrumented network and scaling remain to be established |
| R12 · [EnG2S](series/eng2s-d02/README.md) | Industrial compressed air, 867 hidden rows | Mean absolute error of 0.05849 versus 0.17029 with persistence in workbook units | No peak, timestamps missing, final 720 values identical |
| R12 · [D01 replay](series/h2-simnet/README.md) | Analytical reference and third-party simulation | 148 events in reference case. Identical journal across 210,000 values from 14 `down` channels with restart at 12,500 s | No thermodynamic or channel location check on this dataset |
| R12 · [Hydraulic estimation](../../testing/estimation-d02-results.md) | Quasi-steady analytical solution | MAE in Pa of 110.427 for persistence, 38.175 for Huber and 35.532 for the window over 4,191 common times | Single pipe. Six times without downstream estimate for the window, eight for snapshots |
| R12 · [Physical relationships](series/h2-simnet-d02/physique/README.md) | Development check on two hidden sensors | PS2 reaches 99.40% coverage. MFS4 remains below threshold at 89.81%. | No independent period. Balance alone cannot determine MFS4. |
| R12 · [Statistical reconstruction](series/h2-simnet-d02/results.md) | Third-party simulation with hidden ground truth | 15,000 points per channel. Accuracy and coverage failures on PS2, coverage failure on MFS4 | Parameters and thresholds retained. Reserve another dataset before changing the model |
| R12 · [D03 forecast](../../testing/forecast-d03/README.md) | Public hourly consumption, chronological evaluation | Selection in 2024, test in 2025. In main scenario, 8,616 common slots per distribution series and 7,728 for power plants | Final aggregates and assumed availability times. Pressure measurements and weather forecasts at issue time are missing |
| R12 · [D03-26 intervals](../../testing/forecast-d03/resultats26.md) | Five ODRÉ aggregates from January to October 2026, two simulated delays | 72,960 verified forecasts and 72,480 pairs. Better mean Winkler score in all ten cases | No case meets all criteria. Correction rejected. Reader corrected after opening documented separately |
| R12, R13 · [D04 prediction](../../testing/anticipation-d04.md) | Periodic series, analytical solution and transient simulation | Maximum nominal downstream discrepancy of 67.412 Pa. Fifteen nominal crossings at the same 60 s sample. Forty complete windows, thirty-two with failure and restart | Synthetic isothermal pipe. Cold restart time reaches 1.225 s, outside current cycle budget |
| R14 · [D05 incidents](../../testing/incidents-d05.md) | Three synthetic volumes, ten held-out trajectories | 5/7 losses, 3/3 drifts, 5/5 outages. Both missed losses and both ambiguous locations retained. | Balance diagnostic on bounded signals. No field test. |
| R15 · [D06 access](../../testing/access-and-restore-d06.md) | Route matrix and disposable SQLite database | Role-based rejections, journal unavailability, concurrent validation and restoration with registry | Single instance. Human decisions leave numerical status and physical limitations unchanged. |
| R13, R15 · [D07 connectors](../../testing/connecteurs-d07.md) | History, SQLite copy and synthetic stream | Interruption at packet 40, 100 unique events and five retransmissions. Permission check before access. | No actual SCADA integration. Output collector simulated. |
| R11, R13 · [Decision on an estimated state](../../testing/transport-plan-d08.md) | D04 pipe and simulated clock | Check the 60 s window, frozen past, archive and renomination | Single state at the start of D. No implicit cost on this state. |
| R13, R15 · [Interruption and restart](../../testing/continuite-d09.md) | One consumer and eight queued studies | Compare every block and all 24 outputs to the continuous reference. Count losses after capture. | Cold recovery from copy without automatic failover. |
| R12 to R15 · [Replay report](../../testing/recette-d10.md) | Sealed D01 to D05 archives and D07, D08, D09 transports | Check fingerprints, gaps, rejections and end markers. PS2 and MFS4 failures retained. | The historical archive report does not replace current acceptance testing. |
| R16 · [Offline training](../../testing/formation-e01.md) | GasLib-11 and synthetic event | Acknowledgment at 40 s, action at 50 s and expected replay score of 2/2 | No actual control. Roles local to the scenario. |
| R17 · [Pig tracking](../../testing/pig-tracking-e02.md) | Prescribed routes and branches on GasLib-11 | Check arrival at 6,000 s on reference case and stop at ambiguous branch | No pig dynamics or calibration on a real pipe. |
| R19 · [Energy per interval](../../testing/comptage-e04.md) | Two hours at the same reference state, ODRÉ reconciliation | 2,200 kWh over 200 m³. Without the second hour, subtotal of 1,100 kWh and total unavailable. | No billing authorization. |
| R20 · [Low-pressure distribution](distribution/e05/README.md) | Tree, loop, riser, pressure reduction and discrete catalog | Two branches at 8 g/s, top at 103,667.134 Pa absolute for 38 m elevation difference | Kraków measurements cannot support dynamic qualification. |
| R21 · [Sonic expansion](transient/e06/detente/trajet/README.md) | Delays at eleven more distant sensors in the same test | Of 55 comparisons, 42 comparable delays, nine doubly censored cases and four predicted drops absent from observations | Theoretical balances only, no outlet flow measurements |
| R21 · [Wall friction](transient/e06/detente/paroi/README.md) | Ideal gas on three meshes, same eleven sensors | At 5.13 MPa, mean error for 42 delays falls from 2.026 to 0.954 ms. Results worsen for drops of 2 and 5 bar. | Constant Darcy factor, diffused front and unmeasured discharge flow. |
| R21 · [Rapid transients](transient/e06/README.md) | Single-phase gas, intact pipe | Reject out-of-scope fields in both calculation workflows and preserve supported operations | No rupture or phase change simulation. |
| R22 · [Migration and rollback](../../testing/deploiement-e07.md) | Installation of two versions on disposable copies | Check migration from 3 to 4, two concurrent writes, ZIP integrity and separate restoration | Single Linux instance. No on-site deployment. |
| R23 · [Dew point over liquid water](hydrates-e08/rosee/README.md) | 28 points from two ThermoML publications | Mean absolute errors of 3.746 and 8.693 K | A supplied dew point remains mandatory in the product |
| R23 · [Hydrate risk](hydrates-e08/README.md) | Methane and pure water, NIST SRD 156 | 18 in-domain references out of 23. Two points disagree with the bracket. | Supplied dew point. No kinetics or free water mass calculated. |
| R08 · [Cuts on the 4,197-node network](../../../scripts/r08-4197/nominations.md) | GasLib v1 topology and decisions, 2,859 nominations | Regulator 110 prevents equilibrium in every case under a strict reading of bypasses | Allowing [inventory depletion](../../../scripts/r08-4197/inventory.md) under Papay, 2,843 cases excluded over 24 h and 16 undecided |
| R18, R08 · [TransHyDE hydrogen](transhyde/README.md) | SIMONE results published in an appendix | Hidden pressure on calibrated pipes. Relative inventory under prescribed states. | Retrospective studies without a full network solve or competing run times. |
| R18 · [Pure substance properties](special-gas/e03/README.md) | Pure normal hydrogen and CO₂ | 151 measured densities and 74 measured sound speeds. Independent grid of 60 states across three properties. | No extrapolation to saturation, mixtures or machines. |
| R03, R12 · [Yamal transport](transient/yamal/README.md) and [hidden flow meters](series/yamal-d02/holdout.md) | Complete initial conditions then partial observation | Separate GasTranSim comparison, tuning on A and evaluation on B. | Synthetic series without qualification on industrial sensors. |
| R12 · [Coupled loops](../../testing/estimation-d02-multiloop.md) | Three loops, two after closure, degraded measurements | Across 20 common pressures, mean absolute error of 15.790 Pa for snapshots and 15.249 Pa for the window versus 885.158 Pa with persistence | Usable injections exact, loss law shared by reference and inversion |
| R12 · [Single-loop estimation](../../testing/estimation-d02-mesh.md) | Synthetic benchmark over 864 times | Two hidden pressures, sensor bias, lost observations and rejection of islands | Successive states of a passive loop. No real-network comparison. |
| R05 · [Coupled reservoir](transient/r05/README.md) | Two nodes, zero-volume resistance and isothermal reservoir | Check flow, inventory and pressure by step refinement and mass balance | Ideal gas. No underground storage or pipe volume. |
| R06, R15 · [CPU load](../../testing/cpu-budget.md) | Linux container and cgroup v2 | Verify quota, affinity, native libraries, Rayon pool and client concurrency | The service cap reserves no resources for other processes on the machine. |
| R05, R06 · [Hourly output](transient/b13/README.md) | Time error estimation on a slow ramp | Compare the same times against a prescribed 75 s step. | Intermediate extrema remain unbounded. |
| R08 · [Transport on 582 nodes](benchmarks/temoin-582/README.md) | Twelve hours, five stations compressing | Check bounds and calculation refinement. | Synthetic variant without industrial station maps. |
| R05, R06 · [Measurements on 135 nodes](benchmarks/d14-full-networks/README.md) and [parallelism](benchmarks/d14-full-networks/parallele.md) | GasLib-135, 3,533 cells, 86,400 s | Pairwise identity checks for trajectories and binaries. Elapsed time, CPU and memory measurements. | An exploratory run on a shared workstation cannot substitute for 20 pairs on a dedicated host. |
| R08, R11 · [Planning at a fixed CPU budget](planning/c12.md) | Eight C11 variants and four concurrency policies | Check frozen history, 360 kg delivered, inventories and balances. Same decision across all four policies. | Short case. Large scales require separate testing. |
| R07, R08 · [Bulk gas transport on 4,197 nodes](transient/c05/README.md) | Multisource bulk gas and synthetic profile | Compare reference transport and C02 reduction at the same horizon. Require 24 outputs and an absolute balance tolerance of 10⁻⁷ kg. | The 24 h run without reduction passes the balance check. Stop at 81,225 s with 256 parcels per pipe. Both scenarios have pressure violations. |
| R01 · [GasLib-39 revision](../../testing/corpus/README.md) | Ten nominations, six zero bounds | Ten strict rejections and ten imports after explicit decisions. Check the link between reviewed bytes and the revision created. | No implicit validation of controls or network feasibility. |
| R05, R06 · [Vectorized loop](benchmarks/b13-simd/README.md) | 3,533 synthetic cells, ten runs | Check each fingerprint and verify instructions in the tested binary | Local computation benchmark. No solver gain established. |
| R03, R05 · [Step estimators](transient/b13/README.md) | Pipe with reversal and operations | Retain stops, compare pressure, flow and inventory at common times, measure switch times | Local error estimation cannot bound the trajectory. |
| R09, R11 · [Transport on 582](nominations/c12-582/README.md) | Published nomination and explicit setpoints | Check margins, inventory and flow, including rejected activations | Test with prescribed controls and no guarantee of optimality. |
| R02, R04 to R06 · [Days with active equipment](transient/b14/journee.md) | Nine nominal, peak or outage days | Repeat each case from cold. Check 24 outputs, margins, switches, balance and final inventory. | First campaign on the restart version, five runs reach the horizon, none meets all criteria. |
| R02, R04 · [Initial equilibrium](transient/b14/interface.md) | Completed run, stream, archive import and replay | Compare fields against the Rust service. Retain a negative diagnostic and distinguish a missing field. | Final convergence, initial stationarity and limit compliance are separate checks. |
| R13, R15 · [D09 admission](../../testing/continuite-d09.md) | 13 submissions and cold restoration | Maximum of 6.301 s before, 0.0192 s after. Reading at 6.866 s and 24 outputs obtained at 64.048 s after restart. | One instrumented comparison in debug mode. No on-site availability guarantee. |
| R13 to R15, R22 · [Attestations and migration](../../testing/deploiement-e07.md) | Disposable copies of schemas 3, 4 and 5 | Check archives, journal and approvals after migration and rejection of incompatible versions. Reject coordinated rewriting of the transport file. | Attestation depends on the copy containing its audit. No permission to publish to an installation. |
| R04, R05 · [Station at startup](transient/b14/equilibre-initial.md) | Gas-driven and electrically driven machines | Compare equations at zero, accepted steps and counterexamples with modified controls and speeds | Old states without local unknowns may produce a false diagnostic rejection. |
| R11 · [Prefix restart](planning/c12-prefix.md) | Eight C11 reference cases, six common prescribed steps | Compare trajectories, balances and decision against the full solve with counterexamples using modified parameters and schedules | Excludes composition transport, thermal effects, rejections and step adaptation. |
| R12 · [Dynamic estimation](series/d02-dynamic/README.md) | Four nodes, variable boundary, held-out target | Compare errors and interval coverage against persistence using predefined criteria. | Independent computational benchmark without field sensors. |
| R08, R09, R11 · [Transport day](nominations/c12-day582/README.md) | Nominations modified by benchmark assumptions | Hold and redistribution compliant over 288 steps each. Cumulative redistribution defect of 4.72 × 10⁻⁸ kg. | Prescribed controls and [fictitious price](nominations/c12-day582/cout.md), no optimum. Historical rejection remains documented. |
| R08 · [Transport reserve](transient/c05/reserve/README.md) | 4,197 nodes, shared capacity checked at every accepted step | Verify all 324 comparable steps, transport balances and daily coverage. | All-open case without guaranteed pressure compliance. |
| R08 · [Regulated terminal sectors](../../../scripts/r08-4197/radial.md) | 12 sectors derived from bounds on the 4,197-node network | 90 corrections, no new pressure violations, anchors retained | Steady state, synthetic setpoints, 669 nodes and 1,967 pipes out of bounds |
| R05 · [Reservoir and pipe](transient/r05/pipe/README.md) | Zero resistance, ideal gas, no convection | Check transfers, inventories, system balance and hold time separately. | Coupling example outside the service, idealized conditions. |
| R05 · [Resupply over 24 h](transient/r05/pipe/day24/README.md) | Discrete characteristics and separate check at first acoustic return | 432,000 kg delivered on each of three grids, identical second run | Ideal reservoir and frictionless pipe, no qualification of an actual site |
| R11 · [Plan comparison](planning/c11.md) | Replay of two days and a renomination | Reject a declared cost without review, a delivery offset late and depletion of opening inventory. | Comparison covers reported intervals. C11 benchmark remains separate. |
| R10 · [Capacity with machines](nominations/c08/active/README.md) | Three nodes, fixed costs and controls | Compare graph bound, pressure, fuel, service and discounted investments to the analytical reference. | Synthetic case without continuous fleet optimization. |
| R04, R06 · [Station settings](transient/b14/calibrage.md) | Independent screening on 11, 40 and [135 nodes](transient/b14/commandes135.md) | Compare starts, peaks and outages against the 24 h benchmark. | Efficiency assumptions for a derived copy of the 135 network remain excluded from original controls. |
| R02, R06 · [Reading daily runs](../../testing/etude-b14.md) | Reference file and unknown fingerprint | Check settings actually submitted and replay of rejections. | Fingerprint covers inputs without guaranteeing convergence. |
| R02, R06 · [F1 reconciliation](../../testing/temps-etude-f1.md) | Three variants per size and two separate services | Check run times, inventory, revisions and coverage. Discard incomplete evidence. | Timing thresholds are internal and provisional. |
| R11 · [Mass delivered per interval](planning/c11-service.md) | Two outlets, opposing initial errors, tests with both laws and a constructed measurement | Require 60 kg per customer per minute after restart and reject two opposing discrepancies of 35.355 g introduced in the register. | Mass checks qualify neither energy nor composition delivered. |
| R01, R04 · [Units and withdrawals](transient/b14/nomination135.md) | Three daily demand profiles on 135 nodes | Reconcile 7,425 values with XML volumes and detect a local discrepancy at constant total. | Demand is independent of actual service. |
| R16 · [Guided training](../../testing/formation-e01.md) | Two participants on an isolated workstation | Compare archives from the console and reference file, then replay decisions. | Roles declared for this exercise. No actual controls. |
| R02, R06 · [Variant after replay](../../testing/etude-b14.md) | Replayed study file, including cases with no output or accepted state | Check file, revision, schedule and parameters for all three candidates. Reject uncertain attributions. | Steady-state start, up to 135 nodes, 512 components, 24 h and 289 distinct hydraulic times per variant. |
| R01, R02, R06, R11 · [Reviewing studies](../../testing/parcours-etude.md) | Navigate from calculation to decision and identify the outlet near its limit | Check network, replay revision, pressure conversion and rejections on desktop and mobile. | Margin covers documented outlets. Last published output may precede the requested end. |
| R03 · [Closure triggered by computed pressure](transient/isolation-r03.md) | Acoustic pipe and upstream valve, three meshes | Check closure delay, decreasing errors, isolated section balance and an unreachable threshold. | Analytical case before return of the closure wave. |
| R03 · [Regulator switching](transient/b05/regulateur-r03.md) | Acoustic pipe with flow limit and downstream pressure | Two switches each bracketed within 31.25 ms at the finest step | Five discretizations over three seconds, no friction |
| R04 · [Imported power values](stations/entrainements-r04.md) | Turbine and gas engine, XML measurement reading | Check conversions, mechanical power, fuel and explicit rejection of insufficient chemical input. | Catalog points without transient validation or refitting of the law for the 135 network. |
| R02, R06 · [Handover of the 40 network](../../testing/passation40/grille-operateur.md) | Three variants, another installation, one deliberately modified item | Compare archives, three exports and the record of pressures and inventory. Record assistance and rejection separately. | The value reader alone cannot establish autonomy or physical validity. |
| R14 · [Loss review](../../testing/incidents-d05-pertes.md) | 627 held-out slots | Reconstruct balances and sets of possible sections, retaining periods without balances. | 5 losses out of 7, 3 unique locations and 2 ambiguous at first alarm. |
| R15 · [Continuity after restoration](../../testing/recette-d10.md) | D09 v2 report | Reject a different input under the same identifier and partial restoration of mappings or freshness. | Consolidation cannot certify common executable provenance. |
| R23 · [Incompatible intervals](hydrates-e08/inversions/README.md) | Archived pressure and temperature uncertainties | Check inversions before interpolation and edges of both exclusions. | Retain an indeterminate answer in both bands. No deposition diagnosis. |
| R18 · [Row-by-row reconciliation](special-gas/e03/precision/README.md) | 151 H₂ densities and 74 CO₂ sound speeds | Reconstruct properties in SI, match the 225 Rust rows and examine the 14 H₂ uncertainty exceedances. | Pure substances in declared ranges. Reconstruction reuses GERG coefficients. |
| R06 · [Nominal and peak comparison](../../testing/etude-b14.md) | Two study files at the same revision | Reconcile displayed and exported values with both replay responses. | Comparison uses common outputs only without interpolation. |
| R11 · [Two speeds at identical demand](transient/b14/choix40.md) | Pure methane, 29 customers and 24 h, shared history until noon | Check 696 hourly masses, step-end flows, fuel, inventory and second run | No ranking if service or assumptions diverge |
| R11 · [D and D+1 on the 40 network](planning/plan49.md) | Profiles interpolated over 25 then 24 h, two station speeds | 300 common steps, 588 per variant, 29 outlets verified, two matching runs | No tariff or provenance at the anchor, no economic ranking |
| R03, R04, R07, R12 · [Synchronized data](series/README.md#reserve-measurements-for-validation) | Instrumented network | Search and eligibility review available | No complete instrumented network result retained to date |

## Transition checks for work package L0

These regression checks ran on the L0 branch before removal of engine 0.2.x. They tested the distinction between a usable state and an unfinished calculation. [L0 revision tested](https://github.com/Improba/gazflow/tree/18dab6a)

| Case | Input | Expected result | Test |
|---|---|---|---|
| Unconverged N-1 | Newton iterate returned with a residual above tolerance | Case counted as unresolved | `contingency_does_not_count_an_unconverged_iterate_as_held` (test removed with engine 0.2.x) |
| Partial-load capacity | Continuation capped below requested load | Flow fraction unavailable | `study_sink_does_not_report_a_fraction_at_unconverged_nomination` (test removed with engine 0.2.x) |
| Reconstructing an IPOPT point | Equal pressures at both ends of a horizontal pipe, demand of 3 Nm³/s, reported residual of 0.000001 Nm³/s | Recomputed balance at published pressures is about 3 Nm³/s. Result unresolved. | `ipopt_rejects_an_inconsistent_residual_at_the_published_pressures` (test removed with engine 0.2.x) |
| TRR154 comparison | Pressures identical to reference | Test accepts zero discrepancy | `test_trr154_steady_smoke_accepts_exact_pressure_match` (test removed with engine 0.2.x) |

The [historical protocol](../../archive/v1/validation.en.md) describes regression thresholds for version 0.2.x.

## Steady-state gas quality L8a

| Synthetic case | Independent check |
|---|---|
| Two sources at 500 mol/s each, CH₄ and H₂ | 50 mol% H₂ at the outlet and molar gross calorific value equal to half the sum of the two pure-gas gross calorific values. |
| Same supply on a small meshed network | Normalized molar residual for each constituent at most 10⁻¹⁰. Flow direction, branch compositions and local density verified. |
| Energy delivery with modified inlet compositions | Power withdrawn and flow conversion to metering conditions. |
| Uniform gas or two sources at different temperatures | Bitwise-identical homogeneous hydraulic replay. Mixing temperature verified by enthalpy balance. |
| Local station fuel | Consumption determined from the mass-specific net calorific value of the suction mixture or of H₂ supplied by the external node, using molar values at 0 °C from ISO 6976. Fuel flow checked to 10⁻¹⁰ relative tolerance, with checks of two-port balance and delivered mixture. [Single-station test](../../../back/crates/gazflow-core/tests/steady_l5c.rs) |
| EOS table with two source mixtures | Meshed solution at 50 mol% H₂. Pressures and cell density within 10⁻⁶ relative to direct GERG. A mixture outside the CH₄/H₂ segment makes the problem ill-posed. |

[Work package tests](../../../back/crates/gazflow-core/tests/steady_quality.rs) · [Assumptions and units](../model/06-quality-energy.md)

## Local device laws L5a

| Device | Reference case | Test scope |
|---|---|---|
| Check valve and regulator | Truth tables, drop from 70 to 20 bar, cascade, flow sharing with and without droop, boundary modes | Local residuals and constraints, derivatives and complementarity. [Local tests](../../../back/crates/gazflow-core/tests/complementary_elements_l5a.rs) |
| Cv valve | Manual IEC 60534 calculation under subcritical and choked conditions, forward and reverse | Mass flow, constraints, domain and derivatives at transition. [Cv tests](../../../back/crates/gazflow-core/tests/cv_valve.rs) |

The 21 [network tests](../../../back/crates/gazflow-core/tests/steady_l5a.rs) cover mass balances, switching from an initial state with two incorrect modes, floating zones and active bounds. An indeterminate flow split between two ideal regulators at the same setpoint produces a named diagnostic. Individual caps that impose the split yield a solution. The [validation report](diagnostics/network-regulation-l5a/README.md) gives expected values and references.

## Compressor stations L5b and L5c

| Study | Verified observation |
|---|---|
| GasLib-11 and 24, stations in service | Eight cold-start iterations for each study. Machine margins and fuel consumption checked against published controls and boundary flows. [Synthetic studies on complete networks](stations/service.md) |
| GasLib-40 and 135, V4 comparison | Differences for all pressures and signed flows, independent verification of GasModels points and checks of port limits. [Protocol, conditions and maxima](stations/README.md) |
| GasLib-582, nomination mild_618 | Named structural failure, then convergence failure after cuts with signed nodal imbalance. In direct steady-state calculation, parallel stations at identical setpoints share flow according to their weights ([station flow sharing](../model/04-station-control.md#parallel-network-stations)). NoVa returns `not_found` with the anchor covering fuel. All 76 decision combinations from the `.cdf` are ruled out for explicit reasons (see the [nominations report](nominations/README.md)). [v2 diagnostic and historical countertest](diagnostics/compressor-bypass-582/README.md) |
| Station reporting and derivatives | Three historical failing cases and v2 regression checks for flow, actual active setpoint and derivative at saturation. [A-M13, A-M17 and A-M18](diagnostics/legacy-station-reports/README.md) |

## Import and data integrity L3

| Check | Reference | Result and regression test |
|---|---|---|
| Networks and equipment for six GasLib instances | 16 corpus fingerprints, published topologies and catalogs | Read 11, 24, 40, 135, 582 and 4197 nodes, preserving gases, ζ and maps. `published_topologies_and_catalogs_load_without_normalizing_mixed_densities` |
| Nominations and pressures | GasLib bounds, declared normal densities and explicit pressure reference | A bound remains a bound. A missing density requires an explicit value. `gaslib4197_needs_declared_outlet_densities` |
| Local regulator setpoint | Alternative `pressureSet` or differentials in `Gas.xsd` | 20 barg gives 2,101,325 Pa absolute with the reference atmosphere. `local_regulator_setpoint_and_terminal_losses_survive_network_import` |
| Mapping | CSV, GeoJSON, Shapefile and topology error corpus | Identifiers, units, projection, geodesic lengths and named errors. `projected_shapefile_uses_prj_and_rejects_conflict`, `named_diagnostics_for_mixed_geojson_topology_corpus` |

[Data model](../../architecture/data-model.md) · [Mapping guide](../../architecture/cartographic-import.md) · [File fingerprints](../../testing/references/gaslib-import.sha256)

## Foundation contracts L1

| Case | Reference | Test or target |
|---|---|---|
| Absolute and gauge pressure, signed flow, volume conditions | Explicit SI values and reversible conversions | `gazflow-core --test foundations` |
| Convergence diagnostics and provenance | Option bounds and input fingerprints | `gazflow-core --test foundations` |
| Calculation isolation | Library without access to runtime environment, storage or web | `gazflow-core --test architecture` |
| Local differentiation without allocation | Polynomials with closed-form gradients and Hessians | `real`, `elements` and `ad_no_alloc` tests |
| Sparse LU on a saddle-point system with 100,000 unknowns | System residual, fill-in, Git baseline medians | Criterion benchmark `sparse_saddle` |

## Gas properties L2

| Case | Level | Reference | Tolerance and discrepancy | Test |
|---|---|---|---|---|
| [GERG grid](cases/gerg-nist-grid/README.md) | V2 | NIST AGA8 Part 2 in C++, 294 states and 10 quantities | `1e-6` relative per quantity and state, threshold met | `gas_validation::nist_gerg_grid_replaces_legacy_pr78_and_threshold` |
| [GERG and HEOS cross-check](cases/gerg-nist-grid/recoupement-heos.md) | V2, cross-check | CoolProp HEOS | Separate diagnostic, 42 states where unconstrained HEOS flash fails retained | NIST case and separate HEOS output |
| [CH₄/H₂ binary properties](h2-binary-thermophysics/README.md) | C01, experimental comparison | 391 ThermoML densities and nine measured sound speeds | GERG Rust/C++ agreement to `1e-6` relative. Bias and discrepancies against measurements described by range and related to published uncertainties | `scripts/validate-h2-binary.py` |
| Continuity of ρ with H₂ content | T2 | One-sided derivatives of the same GERG formulation at 70 bar and 288.15 K | Left and right limits agree on the grid with 1% spacing | `gas_validation::gerg_density_has_no_blend_breakpoints_in_hydrogen` |
| [H₂/CH₄ mixture viscosity](cases/viscosity-owuna/README.md) | V2 | 15 capillary viscometer measurements, Owuna et al. (2024) | Expanded uncertainty and correlation scatter, maximum discrepancy 4.04% | `gas_transport::viscosity_matches_independent_capillary_measurements` |
| Pressure, pressure-temperature and simplex tables | V2, differential | Direct GERG evaluation on independent fine grids | `1e-6` relative on Z. Maximum differences `3,46e-10`, `1,29e-8`, `4,59e-8` | `gas_tables` |
| Local isothermal ternary spline | V2, differential | Direct GERG evaluation at 27,541 probes on each of eight CH₄/H₂/N₂ ternary isotherms | `1e-6` relative on Z, maximum difference `8,406e-7`. Joins, boundary and off-node derivatives verified | `local_gas_table` and example `simplex_local_validation -- --api` |
| Local splines for general isothermal mixtures | V2, differential | GERG evaluated on H gas/H₂ and H gas/H₂/B gas at 250, 288.15 and 350 K | Relative Z error, calibration maxima `4,75e-7` and `4,87e-7` checked on a second grid. CO₂/H₂ rejected at 250 and 288.15 K | `local_isothermal_sources`, example `local_source_validation` |
| Local thermal mixture tables | V2, differential | GERG on CH₄/H₂ and CH₄/H₂/N₂ from 250 to 350 K with variable pressure and fractions | Calibration at 31 temperature nodes, relative maxima on Z of `4,769e-7` and `8,303e-7`. Independent ternary grid `2,417e-7`. Rejection on memory overrun or calibration failure | `local_thermal_table`, example `verify_thermal_local` |
| [Cost of mixture thermal calculations](../model/01-gas.md#local-thermal-tables-with-multiple-sources) | TP | Criterion, 64 states varying in pressure, temperature and composition | Binary and ternary Bernstein `1,659 / 4,883 µs`. Local spline `0,304 / 0,836 µs` on repeat evaluation of Z and derivatives, target unconfirmed | `gas_eos` and `thermal_local` diagnostic |
| [Calorific properties](../model/calorific-iso6976.md) | V2 | ISO 6976:2016 Annex D workbook, three mixtures | `2e-12` relative to workbook calculation, threshold met | `calorific::annex_d_dry_and_wet_gases` |
| [Direct and tabulated GERG cost](../model/01-gas.md#evaluation-cost) | TP | Criterion, direct GERG with 1, 5 or 21 constituents and six tabulated configurations | Z with gradient and Hessian in 0.111 / 0.088 / 1.236 / 0.130 / 0.058 / 0.123 µs against a 0.2 µs target, remaining gap for Bernstein | `cargo bench -p gazflow-core --bench gas_eos` |

## Machine thermodynamics L5b

| Case | Reference | Check |
|---|---|---|
| T_CS2_M4 at 5,200 rpm and 4 m³/s | GasLib-11 coefficients and NIST methane state at 25 bar and 300 K | 3.131082 MW at the shaft and 322.0693 K at discharge by enthalpy balance (322.6620 K with the former closed form). [Independent calculation](../model/04-stations.md) |
| Same point, GERG isentropic variant | NIST C++ at discharge pressure, entropy and enthalpy inversion | 39,219.20530 J/kg and 322.06886 K. [Test](../../../back/crates/gazflow-core/tests/machine_thermo.rs) |
| Turbo map and envelope | GasLib-11 polynomials at 5,200 rpm, interpolation between two measured speeds | 39.22017056 kJ/kg, efficiency 0.84043116736. [Map and margins](../model/turbo-gaslib.md) |
| Nominal reciprocating compressor | Displacement, speed, torque and ratio, GasLib-582 record | Four cases including derivatives and limits whose convention remains open. [Reciprocating compressor](../model/piston-gaslib.md) |
| Drives and fuel | GasLib-582 gas engine measurements and 16 GasLib-4197 turbine points | Maximum turbine power discrepancy of 0.865 kW. Synthetic electrical tests and nine-coefficient import check. [Drives](../model/04a-drives.md) |

## Transient constituent transport L8b

| Case | Level | Reference | Tolerance and check |
|---|---|---|---|
| Front in two pipes in series | V1 | At uniform flow of 2 kg/s, inventories of 4 and 6 kg give transit times of 2 and 3 s. | Pure composition on each side of the front until arrival at 5 s, zero front width, 10⁻¹⁰ for balances. |
| Reversal and simultaneous withdrawals | V1 | Integrated port flows and amounts of substance in pure parcels. | 2 kg of H₂ recovered after reversal. Two withdrawals share the last parcel without double counting, balances to 10⁻¹⁰. |
| Meshed junction and internal or external fuel | V1 | Equimolar CH₄/H₂ inputs, instantaneous recirculation and prescribed mass splits. | 50 mol% H₂ delivered, moles withdrawn by stations and constituent residuals checked to 10⁻¹⁰. |
| Merging and restart | T2 | Sum of amounts of substance before merging and serialized state log. | Mass and moles conserved, valid restart with identical topology, invalid states rejected. |

[Constituent transport tests](../../../back/crates/gazflow-core/tests/transient_transport.rs) · [Hydraulic coupling tests](../../../back/crates/gazflow-core/tests/transient_quality_coupling.rs)

## Transient parcel thermal model L7b

| Case | Level | Reference | Tolerance and check |
|---|---|---|---|
| Parcel advected through a horizontal pipe | V1 | At constant flow and heat capacity, temperature difference from soil attenuated by `exp(−π D U L/(ṁ cₚ))` after transit time. | Mean delivery temperature within 10⁻⁶ relative tolerance. Halving the step for a ramped injection reduces error by a factor greater than 1.8. |
| Adiabatic material trajectory with uniform varying pressure | V1 | Ideal gas with constant heat capacity, `T₂/T₁ = (p₂/p₁)^(R/cₚ)`. Specific volume prescribed by EOS. | Time refinement for pressure work. Work in each interval equals current volume times pressure change to 10⁻¹² relative tolerance. |
| Junction mixing, cooled compression and throttling | V3 | Prescribed flows, direct GERG enthalpies for inlets, fuel and discharge stream. | Enthalpy conserved during mixing and in the adiabatic device to 10⁻¹⁰ relative tolerance. Separate balances for fuel and station input. |
| Closed pipe exchanging heat with soil | V1 | Ideal gas in a horizontal pipe, zero flow, constant heat capacity. | Exponential relaxation to within 10⁻⁶ K. On restart, pressure follows the new temperature at constant linepack. |
| Pressurization with TR-BDF2 | V3 | Uniform pressure change, known geometric volume. | Pressure work within 10⁻⁶ J, internal balance within 10⁻¹⁰ of the energy scale plus the certified hydraulic defect. |
| Schedule, flow direction and initial thermal state | V3 | Temporary temperature overrides, withdrawal reversal, restart from a steady profile. | Euler restart at jumps, temperature required for injection after reversal, initial densities calculated on each side of cells. |

[Thermal tracking tests](../../../back/crates/gazflow-core/tests/transient_thermal_transport.rs) · [Network thermal coupling tests](../../../back/crates/gazflow-core/tests/transient_thermal_coupling.rs) · [Thermal assumptions](../model/05-thermal.md)

## On-demand transient output

The [v2 contract test](../../../back/crates/gazflow-server/tests/api_v2/extended.rs) compares outputs at 20, 80 and 120 s with the same steps in the full trajectory on an identical schedule. It requires equal JSON objects and checks the last accepted time after interruption over HTTP, via WebSocket and on replay. Thermal tests with gas quality and conditional event tests also check final-state-only selection.

The synthetic 24 h case uses a 1 km pipe and inlet pressure decreasing linearly from 50 to 49.9 bar absolute. Both runs impose a 60 s step and the same hourly step ends. The test checks that the stamp and 24 hourly results match their counterparts in the complete series. It also checks CSV export times and JSON readback.

For this case on 15 December 2026, the full JSON export of 1,440 steps occupied 588,534 bytes versus 11,030 bytes for 24 hourly outputs. This 98.1% saving applies to file size on this network. The solver accepted 1,440 steps in both modes. To reproduce the measurement, run the following command from the repository root.

```bash
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-server --test api_v2 hourly_exports_preserve_the_full_day_at_common_breakpoints -- --nocapture
```

## Neutral case comparisons

Each report links input data, independent output and the regeneration command. V1 denotes an analytical solution, V2 a gas property and V3 a theoretical check of the numerical scheme (manufactured solution, conservation, order of convergence or wave propagation). V4 compares the calculation with a second program or published benchmark curves. Before comparison, verify that friction laws, equation of state, reference conditions, orientation and units match. An observation computed with another closure requires a separate cross-check.

The report compares each field using its JSON pointer. The discrepancy-to-threshold ratio is zero for matching values and exceeds one on failure. The analytical comparison for the pandapipes network verifies the oracle independently of the GazFlow solver.

The [transient references](transient/README.md) detail available pressures and flows for Cha09, TRR154 and the Osiadacz triangle. An initial value alone allows initialization testing.

| Documentary reference | Level | Status | Follow-up to work package L6 |
|---|---|---|---|
| [Osiadacz triangle](transient/osiadacz_triangle/README.md) | V4 | Partial reference | Document graphical Osiadacz pressures, graphical Pambour and SIMONE flows, closure parameters and mass basis before a qualifying comparison. |

The Rust fast profile took 0.74 s including container startup in a single measurement on a development workstation after compilation on 4 December 2026. Machine load was uncontrolled, so this gives only an order of magnitude. CI times the profile with a 60 s cap.

For the four GasLib V4 cases, the matrix reports actual solver iterations
without a supplied initial state. CI requires at most 15 cold-start
iterations and also checks pressure and flow tolerances.

The [nomination studies](nominations/) publish both demonstration scenarios, GasModels comparisons for complete nominations and the search verdict on `mild_618`.

The `nova_verify` suite covers anchor flow, bounds, monotonicity and outages on synthetic networks. [Cases and interpretation](../model/08-nova.md)

The `calibration_l10` suite covers work package L10 criteria for evaluating a fit across multiple states.

| Calibration test | Criterion | Docker result |
|---|---|---|
| Twin experiment with six measurements | Both known roughness values fall within their intervals, four rejected rows traced. | Rank 2/2, condition number 1.5594, both intervals cover the reference values. |
| One pressure measurement | Flag insufficient information to estimate two roughness values. | Rank 1/2, no covariance or intervals. |
| Horizontal pipe efficiency | Recover 0.86 to within 10⁻⁶ and identify an upper bound. | Efficiency within tolerance. The 0.80 bound is active, no covariance or interval. |

[Cases, data and interpretation](../model/09-calibration.md#validation).

The matrix below contains 25 comparisons, with 24 passes and 1 cross-model check (CoolProp HEOS, descriptive threshold with no qualifying status). Calculation and benchmark times on this page and in the [numerics report](../model/07-numerics.md) were measured on development workstations with varying levels of load control. Only those identified in the report as measured on an idle workstation are comparable.

<!-- validation-matrix:start -->
| Case | Level | Comparison | Reference | Tolerances | Max error / tolerance | Status | Detail |
|---|---|---|---|---|---|---|---|
| [gerg-nist-grid](cases/gerg-nist-grid/README.md) | V2 | GazFlow | NIST AGA8 Part 2 C++ GERG-2008 | see case | 5.577e-8 | Passed | 2940/2940 within tolerance |
| [v1_dead_end_open_valve](cases/v1_dead_end_open_valve/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 1.899e-8 | Passed | 7/7 within tolerance |
| [v1_equal_end_pressures](cases/v1_equal_end_pressures/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 0.000e0 | Passed | 3/3 within tolerance |
| [v1_horizontal](cases/v1_horizontal/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 1.899e-8 | Passed | 3/3 within tolerance |
| [v1_hydrostatic_column](cases/v1_hydrostatic_column/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 0.000e0 | Passed | 3/3 within tolerance |
| [v1_incline](cases/v1_incline/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 0.000e0 | Passed | 3/3 within tolerance |
| [v1_laminar](cases/v1_laminar/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 6.890e-2 | Passed | 3/3 within tolerance |
| [v1_loop](cases/v1_loop/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 3.850e-4 | Passed | 6/6 within tolerance |
| [v1_parallel](cases/v1_parallel/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 2.072e-7 | Passed | 4/4 within tolerance |
| [v1_series](cases/v1_series/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 2.594e-4 | Passed | 5/5 within tolerance |
| [v1_zero_branch](cases/v1_zero_branch/README.md) | V1 | GazFlow | closed_form | 1e−8 relative, absolute if zero | 1.899e-8 | Passed | 5/5 within tolerance |
| [v2_coolprop_heos](cases/v2_coolprop_heos/README.md) | V2 | GazFlow GERG-2008 | NIST AGA8 Part 2 C++ GERG-2008 | see case | 1.898e-9 | Passed | 189/189 within tolerance |
| [v2_coolprop_heos](cases/v2_coolprop_heos/README.md) | V2 | GazFlow GERG-2008 | CoolProp HEOS | see case | 6.232e1 | Cross-model comparison | 179/189 within the 0.1% descriptive threshold |
| [v2_isenthalpic_throttle](cases/v2_isenthalpic_throttle/README.md) | V2 | GazFlow | CoolProp HEOS | see case | 8.472e-2 | Passed | 3/3 within tolerance |
| [v4_gasmodels_horizontal](cases/v4_gasmodels_horizontal/README.md) | V4 | Oracle check | closed_form | see case | 1.899e-10 | Passed | 3/3 within tolerance |
| [v4_gasmodels_horizontal](cases/v4_gasmodels_horizontal/README.md) | V4 | GazFlow | GasModels.jl WPGasModel / Ipopt | see case | 0.000e0 | Passed | 3/3 within tolerance |
| [v4_morgen_cha09_period](cases/v4_morgen_cha09_period/README.md) | V4 | GazFlow | morgen ode_end / imex1 | see case | 5.674e-1 | Passed | 16/16 within tolerance |
| [v4_pandapipes_gaslib11](cases/v4_pandapipes_gaslib11/README.md) | V4 | GazFlow | pandapipes | see case | 6.265e-8 | Passed | 20/20 within tolerance, cold-start Newton iterations 3/15 |
| [v4_pandapipes_gaslib135](cases/v4_pandapipes_gaslib135/README.md) | V4 | GazFlow | pandapipes | see case | 3.158e-5 | Passed | 276/276 within tolerance, cold-start Newton iterations 8/15 |
| [v4_pandapipes_gaslib24](cases/v4_pandapipes_gaslib24/README.md) | V4 | GazFlow | pandapipes | see case | 9.810e-6 | Passed | 45/45 within tolerance, cold-start Newton iterations 4/15 |
| [v4_pandapipes_gaslib40](cases/v4_pandapipes_gaslib40/README.md) | V4 | GazFlow | pandapipes | see case | 3.884e-6 | Passed | 79/79 within tolerance, cold-start Newton iterations 5/15 |
| [v4_pandapipes_three_nodes](cases/v4_pandapipes_three_nodes/README.md) | V4 | Oracle check | closed_form | see case | 0.000e0 | Passed | 5/5 within tolerance |
| [v4_pandapipes_three_nodes](cases/v4_pandapipes_three_nodes/README.md) | V4 | GazFlow | pandapipes | see case | 3.334e-10 | Passed | 5/5 within tolerance |
| [v4_trr154_gaslib11_initial](cases/v4_trr154_gaslib11_initial/README.md) | V4 | GazFlow | Analytical p² integral with TRR154 FAU inputs | see case | 1.599e-8 | Passed | 14/14 within tolerance |
| [viscosity-owuna](cases/viscosity-owuna/README.md) | V2 | GazFlow | Owuna et al., capillary viscometer | see case | 7.074e-1 | Passed | 15/15 within tolerance |

<!-- validation-matrix:end -->
