# Core plan v2 - work packages

**Work packages 109 to 112.** The [four studies](../science/validation/README.md#work-packages-109-to-112)
add experimental Rust options for ideal parcel volumes, acoustic grid
selection and normal hydrogen viscosity. The Princeton comparison
retains a pressure-loss discrepancy at high Reynolds number. Before
any promotion, test other work distributions at material interfaces,
check local wave extrema and inventory on the reserved networks, and
obtain independent measurements for blends and coupled transients.

**Work packages 104 to 108.** The [results](../science/validation/README.md#work-packages-104-to-108)
separate pressure consistency at a material front from acoustic resolution.
The [data inventory](../science/validation/data106/README.md) led to 341
new laboratory comparisons. Complete instrumented network replay is open.

**Work packages 100 to 103.** The [four studies](../science/validation/README.md#work-packages-100-to-103)
address wave resolution at equal stage count, pressure closure in a
thermal mixture, the cost of storage density and the effect of model
errors on a sampled detector. None changes the default integrator.

**Work packages 98 and 99.** [Current-direction verification](../science/model/verify98.md)
and [lossless characteristic transport](../science/validation/acoustic99/README.md)
are available in Rust. Both remain optional. The
[decision review](../science/validation/impact98.md) prioritizes pressure
extrema and timing over tiny changes in the Newton stopping test.

**Work packages 86 to 97.** The [generality campaign](generality-86-97.md)
separates algebraic accuracy, wave resolution, coupled transport and
assembly cost. See the [validation matrix](../science/validation/README.md#work-packages-86-to-97)
for the remaining analytical failures. Newton refinement and stage replay
are optional Rust controls.

**Work packages 82 to 85.** The [plan and results](precision-82-85.md)
cover acoustic grid selection, saved pressure diagnostics, implicit stages
and the cost of the friction law. Only one of six constructed wave cases
meets every target. See the [evidence and limits](../science/validation/README.md#work-packages-82-to-85).

**Work packages 76 to 81.** The [consolidation campaign](consolidation-76-81.md)
covers the transient controller, regression assertions, generated networks,
compact refinement histories, rapid reversals and layout reuse. All six
packages have local results. [Analytical wave accuracy and scaling](../science/validation/README.md#work-packages-76-to-81)
and the two-second time target remain open.

**Work packages 67 to 74.** The [generality campaign](qualification-67-74.md)
covers restart eligibility, separate grid controls, reserved wave tests, CPU
limits, request options, demonstration data, generated results and native
reproducibility. The reserved tests retain failures.

**Work packages 61 to 66 completed.** The [plan and results](calculs-61-66.md) cover startup, restart at 23 h, transport profile, pipe selection, bounded parallelism, and validation on a bifurcation. The linepack pilot passes one hour on benchmark 1590. The daily duration targets and network instrumented validation remain open. See the [matrix](../science/validation/README.md#work-packages-61-to-66).

**Work package 60 completed.** The [results](qualification-60.md#results) cover parcel refinement, linepack restitution on GasLib-4197, Newton Auto by default on acceptable stages, and thermal startup. The duration objectives remain open for GasLib-135 and GasLib-4197 days.

**Calculation and control.** The [plan for six work packages](calcul-pilotage-59.md) links time-step studies, thermal startup, Newton Auto, linepack tuning, second-order conduction, and multisource distribution.

**Calculation and validation of 27 December.** The [sequence of work](calcul-validation-27.md) separates convergence tests with fixed program from linepack restitution with adjusted program. It also covers node mixing, C4 switch control, Newton policy selection, and soil-network coupling.

**Calculation and validation of 26 December.** The [plan for six projects](calcul-validation-26.md) includes correction of command jumps and density reuse, GasLib-4197 days, Newton experiments, multilayer soil, local refinement, and margin audit. The [matrix](../science/validation/README.md#simulation-and-validation-on-26-december-2026) distinguishes achieved proofs and still open limits. The [two-revision campaign](../science/validation/transient/c05/relaxation57/README.md) is completed. The 32 days cover 24 h. The qualification of linepack restitution, computation time, and node-fixed deviations remains open.

**Review of 26 December.** The [replay and day-to-day comparison tests](../contracts/study-v1/README.md#reading-earlier-versions) cover historical coupling and zero-time instant. The [decision control at 6 h](../science/validation/planning/matin55/README.md) requires full restart and distinguishes a confirmed choice from an undecidable ranking or an inadmissible program. Proofs remain limited to tested cases.

**Thermal report from December 22.** C03 corrects the [successive contact bias](../science/validation/transient/paroi53/README.md). E06 adds the [finite volume exchange in a tank](../science/validation/transient/e06/cuve/echange53/README.md). On [twenty branches](../science/validation/transient/e06/branches53/README.md), the 24 late passes exclude the tested law in this configuration. Network failure remains outside the validated domain.

[Checks on 22 December](essais-reprise.md#evidence-still-needed) · Active network tolerances, a nomination change on GasLib-4197, a day-ahead (D+1) plan with two time steps, log failover, blowdown with twenty branches and gas hydrates in mixtures.

[Decisions of December 22](essais-reprise.md#decisions-on-22-december) · B07, post-reduction service. D03, forecast during a measurement delay. D05, persistent counter discrepancies. E06, rupture exercise and thermal study of the tank. The six partially implemented work packages and four replacement acceptance tests remain open.

[Tank contact B07](../science/validation/transient/regulation46/README.md) · [Full control of command C05](../science/validation/transient/c05/stabilite46/README.md) · [Tracing of pressure minima](../architecture/import-tables.md#transferring-reviewed-minimum-pressures). The first contact is bounded on two synthetic cases before wave return. No additional lot is qualified.

[Measurement of transport times C05](../science/validation/transient/c05/profil46/README.md) · [D03, forecast under interruption](../testing/prevoir46.md) · [D05, windows without balance](../testing/surveillance46/README.md) · [E06, radial diffusion](../science/validation/transient/e06/ondes46/README.md). The six partially implemented work packages and decisions F1 to F4 remain open.

[Public test sequence](essais-reprise.md#additional-measurements) · C05 and C09, ordered transport path. D03, forecast in case of losses. D05, optional index controls. E06, measured oscillations on two air networks. The qualification domain remains unchanged.

[Additional tests of December 21](essais-reprise.md) · Restart, forecast, pressure, and transmission controls have been extended. The six partially implemented work packages and four replacement acceptance tests remain open.

[Results from the six workstreams on 21 December](six-chantiers.md) · Compression, monitoring, maneuvering, large-scale, hydrate, and rupture tests define the limits of acceptance tests F1 to F4. The six partially implemented work packages remain open.

First read [`plan-noyau-v2.md`](plan-noyau-v2.md) (scientific and architectural target, decisions D1–D12) and [`docs/science/audit-2026-12.md`](../science/audit-2026-12.md) (findings `A-…`). This file describes **what to do, in what order, and how to know it is done**.

> **December 21, 2026, public tests.** The [tracking of 23 use cases](parite-donnees-publiques.md) covers migration F1, tank inventory over fourteen days with a forecast error, active network decision, and new confrontations on archives and measurements. B13, B14, C10, C12, D02 and E08 remain partial. Human review and acceptance tests for the four families remain open.

> **December 21, 2026, transient analysis.** [Local calculation and re-read](../quickstart.md#run-calculations-from-the-command-line), [margin check before reduction](../science/model/07-numerics.md#pressure-and-linepack-at-end-of-time-step), [connected load](../science/validation/transient/replication/interconnexion.md) and [four ramps on the 135](../science/validation/transient/b13/pointes/campagne/README.md). Convergence, observed overshoots, and computation time are read separately.

> **December 21, 2026, network study.** [Steady-state input and local engine](../quickstart.md#run-calculations-from-the-command-line), fingerprint checks, flow and margin tables per node, CSV export, and distinction between local rejection and proven impossibility. The five guide calculations cover codes 0, 3 and 4. The [HTTP and CLI controls](../science/validation/nominations/README.md#read-pressures-and-reproduce-the-calculation) apply to the same engine. Scientific criteria and replacement acceptance tests remain unchanged.

> **21 December 2026, B04 and B13.** A subdivision following a restart Euler preserves the space necessary to return to TR-BDF2 and must genuinely advance the end of the test. The [B04 reference case](../science/validation/transient/b04-conditional-events.md#restart-after-a-jump) ends with a tolerance failure. The [tip refinement at 10%](../science/validation/transient/b13/pointes/raffinement.md) distinguishes discrepancies related to internal steps, observation schedules, and mesh lengths. B13 remains partial.

> **E06, numerical verification.** The [start of expansion](../science/validation/transient/e06/detente/amorcage/README.md) reduces the defect to a minimum on a frictionless pipe. Checks of initial passages eliminate both variants. The rejection of pipe ruptures is maintained.

> **20 December follow-up, observation, planning and discharge.** The [acceptance test R12](../testing/observation-prevision-r12.md) passes on the five pressure trials with optional protection. [C10](../testing/transport-plan-c10.md) also verifies the energy in the linepack. The [tank benchmark E06](../science/validation/transient/e06/cuve/README.md) leaves pipe rupture outside the domain. The [usage-based discrepancies](ecarts-simone.md) separate reference cases from replacement decisions.

> **20 December follow-up, R08 and D02.** The [48 independent trials](../science/validation/transient/replication/README.md) pass after correction of the balance. The [reconstruction on coupled loops](../testing/estimation-d02-multiloop.md) extends D02. The six partially implemented work packages and four replacement decisions remain open.

> **20 December follow-up, second benchmark B13.** The [reuse of tables](../science/model/02-pipe.md#cell-history-and-newton-tables-in-transient-mode) reduces the median by 11.5% on a second series of twenty pairs. The [triangle against SIMONE's traces](../science/validation/transient/osiadacz_triangle/simone.md) remains a partial V4 reference. The six partially implemented work packages and four open decisions are unchanged.

> **Tracking of 20 December, public comparison.** The [measurements and deviations by lot](plan-implementation-simone.md#public-comparisons-and-computation-times-20-december-2026) maintain B13, B14, C10, C12, D02 and E08 partials. The median cost on 135 nodes decreases by 18.1% along the same trajectory. The four direct calculations on Yamal satisfy the thresholds. A synthetic test is conducted for restart after flowmeter loss. The strict decisions of 4 197 present two local incompatibilities.

> **Tracking of December 20, isolated pipe.** The [closure study](../science/validation/transient/ondes/suivi/commande.md) uses characteristic finite volumes. The calculation is accessible via the interface and command line. It preserves R03 thresholds on an initially idle pipe and tracks a single front. The network simulation boundaries remain unchanged. The [tests on 4,197 nodes](../../scripts/r08-4197/sectors.md), [sensor validation](../science/validation/series/h2-simnet-d02/physique/README.md), and [experimental audit](../science/validation/transient/e06/azote/README.md) are independent.
>
> **Tracking of December 16, 2026.** Lots A01 to A10 of the [parity program with SIMONE](plan-implementation-simone.md) are locally integrated. The Rust and HTTP paths agree on GasLib-11 under fixed commands. The balance covers accepted steps, before reduction, in calculations, archives, and flows. The [acceptance test on two servers](../science/validation/demo/README.md) covers three [study folders](../contracts/study-v1/README.md).
>
> **Restart point on `4f5310a`.** The [performance](plan-implementation-simone.md#designing-for-performance-and-scalability) becomes a cross-cutting criterion. The 20 exploratory pairs running on eight threads within GasLib-135 require no default changes. The shared CPU ceiling remains to be applied and verified prior to any restart of computations. B13 awaits the [multi-core and SIMD measurements](plan-implementation-simone.md#multi-core-computing-and-vectorization) on a dedicated host. C12 still needs to qualify the resource distribution across scenarios. The campaign on 4 197 nodes was interrupted before 24 h and does not satisfy C05. D05 to D07 remain under review.
>
> [C02](../science/validation/transient/c02-quality-memory/README.md) sets the per-pipe capacity with explicit rejection upon exceedance. [C03](../science/validation/transient/c03/README.md) adds wall and soil memory and injection conditioning as optional features. Previous calculations remain readable. These constructed tests do not constitute a thermal site qualification.
>
> [C04](../science/validation/transient/c04-delivery/README.md) accumulates origins, energy, and quality per delivery on accepted steps. The two-injection reference case and coupling with inversion, control, and thermal components are verified separately. The metering target remains open. For R07, delivery balances agree at 96 control instants distributed over three segments, including after re-opening following a recette change.
>
> [C07](../science/validation/nominations/c07/README.md) classifies discrete controls and submits candidates to independent replay. The three public studies 11 and 40 retain their verified points. None of the 76 `mild_618` choices has provided an accepted point. The replay criterion of step 6 is met on `cold_3104` with five stations shut down. The 14 isolated nodes are analytically completed at zero flow rate. The [training case with equal service](../science/validation/nominations/c07/r09_station_cost.md) compares eight cases against independent calculations. The tariff alters the ranking and an insufficient input balance excludes the gas machine.
>
> [C08](../science/validation/nominations/c08/README.md) compares capacity, service uncertainty, and updated cost with and without reinforcement. The four replay tests are completed by extracting bounds from a GasLib-11 corridor. The study remains limited to a passive network with two boundaries. The [two-pipe counter-test](../science/validation/nominations/c08/r10/README.md) recovers the twelve deliveries and the 217 rejections at enhanced precision. The twelve initial deviations are preserved.
>
> [C09](../science/validation/transient/c09/README.md) assigns costs to linepacks and deliveries over a completed horizon. The versioned calculation `source_mass_v1` distinguishes losses, fuel, electrical energy, and declared fees. The HTTP replay with reduced output restores the same costs and rejects incomplete inputs.
>
> The plan accepts a forecast from D03 with fixed emissions prior to J. The cost comparison C09 requires explicit economic assumptions and comparable deliveries and inventories.
>
> [C10](../testing/transport-plan-c10.md) executes a reference plan and two variants with provided state. The 24 observations before the cut-off are consistent and the rejection of a stale fingerprint is verified. The connection between forecasts and analytical valuation at the manual plan remains to be completed. The [49-hour check](../testing/transport-plan-c10.md#comparison-between-the-two-days) verifies the priority of nominations, the cut-off, loads, and hourly alignment with E04. Even within a block B11, the comparison requires consistency of all accepted steps up to the cut-off. An incomplete historical block prevents cost deviation.
>
> [D01](../testing/replay-d01.md) separates measurement from arrival, checks corrections, and reproduces the log for the analytical case and Simscape series.
>
> [D03](../testing/forecast-d03/README.md) compares four methods across five public ODRÉ aggregates. The reception schedule is simulated. The actual publication dates, available weather at emission, and individual points remain to be documented. The [2026 counter-test](../testing/forecast-d03/resultats26.md) retains the five rejections and the reference method. Historical commands from the sealed protocol have been adapted to the shared quota without affinity.
>
> [B14](../science/validation/transient/b14/calage-pas.md) anticipates the splitting of the last interval at the imposed step. Location thresholds and floor levels remain unchanged. The adaptive termination diagnosis details the active constraints.
>
> [C11](../science/validation/planning/c11.md) compares two searches with identical budgeted limits, replays the transient proposals, and preserves the past, margins, and purchase account. The enumeration R11 and the synthetic network benchmark are covered. The full daily acceptance test C12 remains to be established.
>
> [D04](../testing/anticipation-d04.md) links the replay of observations to estimation, then to four transient windows per available cycle. Expired time slots, failures, and restart delays remain visible.
>
> [D05](../testing/incidents-d05.md) requires the complete hourly grid, including normal periods. The loss below threshold and the one masked by outage remain in the denominator. The [reference test R14](../testing/r14-horloge.md) measures precision and recall at 0.5. The second scenario detects the loss after 300 s, beyond the 120 s target.
>
> [D06](../testing/access-and-restore-d06.md) adds SQLite 4 migration and validation of the examined version. Actions accepted prior to an outage approach the log and persisted results.
>
> [D07](../testing/connecteurs-d07.md) uses service privileges for offline replay. The SQLite reader awaits a frozen copy.
>
> D08 · [Estimated state decision](../testing/transport-plan-d08.md). The review includes the fingerprints of observations, cycle, and plan. Freshness is controlled at the decision point. The R13 verification on the same folder rejects a forecast issued after the decision, its modification, and an aged state of 61 s. Both rejections preserve the original folder.
>
> D09 · [Interrupt and restart](../testing/continuite-d09.md). The log distinguishes between instantaneous data, entries after capture, and resubmission. The synthetic reference case aligns rejections, the validator's decision, the log, and the restored copy fragments. A simple counter is insufficient to prove their preservation. The new acceptance test aligns each receipt with its log on the relevant instance, including when a number is reused after restoration.
>
> D10 · [Replay report](../testing/recette-d10.md). Aggregated measurements, statistical reconstruction, and the hydraulic benchmark yield distinct verdicts.
>
> E01 · [Offline training](../testing/formation-e01.md). A virtual clock schedules the two-role session and debriefing. The readable mode verifies the archive before restoring the action sequence, their dates, states, and score.
>
> E02 · [Tracking a pig](../testing/pig-tracking-e02.md). Replay R17 exports trajectories and decisions from the 12 km case and branch divergences. An independent reader checks the timestamps, positions, and ambiguous stop points of the prescribed-speed reference case.
>
> E04 · [Energy by interval](../testing/comptage-e04.md). Coverage and substitution are published independently of the sum of known intervals.
>
> E05 · [Low-pressure distribution](../science/validation/distribution/e05/README.md). The reference separates absolute gas pressure from local air-relative pressure. The [entry ramp](../science/validation/distribution/e05/rampe.md) recovers the three steady-state splits in both branch orientations and checks the linepack at each step.
>
> E06 · [Rapid transients](../science/validation/transient/e06/README.md). Out-of-domain declarations interrupt the request before simulation creation.
>
> E07 · [Migration and rollback](../testing/deploiement-e07.md). Rolling back to the prior base excludes entries that follow capture. The complementary verification R22 opens two historical archives on a pristine SQLite 5 installation and checks six rejections prior to the two rejections.
>
> E08 · [Hydrate risk](../science/validation/hydrates-e08/README.md). Regions contradicted by two measurements yield an indeterminate response. With a missing or corrupted archive, five diagnostics remain indeterminate. Restoration reproduces the initial output byte by byte.
>
> E03 · [Pure substance properties](../science/validation/special-gas/e03/README.md). Line-by-line comparison covers 151 hydrogen densities and 74 carbon dioxide wave speeds. Measurements and model comparisons remain separated by fluid, phase, and property.
>
> [D02](../testing/estimation-d02-mesh.md) preserves the two historical verdicts. The new run uses an analytical truth and masks two pressures within a horizontal passive loop.
>
> [R05](../science/validation/transient/r05/README.md) compares the isothermal reservoir to a closed solution with back-pressure. A distinct reference case handles a pipe with accumulation.
>
> The [CPU budget](../testing/cpu-budget.md) is shared among the computations. Routine tasks share the ceiling via CPU time quotas and retain the inherited affinity. The actual load undergoes a separate verification.
>
> B13 · [Measurements on 135 nodes](../science/validation/benchmarks/d14-full-networks/README.md). Optional timing on one, two, and four threads. The assembly defect remains sequential. Shared-quota measurements preserve raw times without imposing specific cores. They do not assess performance on a dedicated host.
>
> C12 · [Fixed CPU budget scheduling](../science/validation/planning/c12.md). Seven comparable variants on eight. Strict control excludes efficiency when the schedule and inventory alignment fails. The functional reference under quota assigns no core and produces no speed ranking.
>
> C05 · [Network-wide transport across 4 197 nodes](../science/validation/transient/c05/README.md). The reference run without reduction completes 24 h in 808 steps with a mass residual of 3.646 × 10⁻⁸ kg. The comparison at 256 remains incomplete at 81 225 s. At the end of the run without reduction, 701 nodes remain outside pressure limits. A separate similarity test compares local pressures and total linepack for one, two and eight pipes over two hours and then 24 h. The [pressure check](../../scripts/r08-4197/README.md) examines a single branch at fixed demand. Island pressure references are checked together with their flows and the states of the isolation devices. The first holdout covers 24 h but changes the times of steps 323 and 324. A [separate comparison](../science/validation/transient/c05/reserve/split.md) enforces both step end times without interpolating states. The [C05S measurement](../science/validation/transient/c05/reserve/mesures-c05s.md) reproduces the 324 observations of the capped reference run and covers 24 h. Hourly violation fingerprints match the raw run. At the end, 701 nodes remain outside pressure limits. Analytical replication of 1, 2 and 8 pipes at 2 h and 24 h passes with a relative solver tolerance of 10⁻¹⁴ and the original balance thresholds. [Simultaneous control of twelve sectors](../../scripts/r08-4197/radial.md) restores pressures at 28 nodes and in 62 pipes without moving the seven references. The full network remains outside limits. The [standalone replay](../../scripts/r08-4197/reproduce.md) reproduces nine verdicts from GasLib files, including three rejections, without the original log or solver probes.
>
> [R01](../testing/corpus/README.md) distinguishes the six ambiguous boundaries of GasLib-39 from physical limits. The engineer's choice is recorded with the network revision.
>
> [B13](../science/validation/benchmarks/b13-simd/README.md) compares a scalar loop to an automatically vectorized loop. The full network calculation remains unchanged.
>
> [B13, controls on December 20](../science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md). The day with maximum time step of 300 s remains out of budget at 9.858 s in median. The relative performance check of verification #135 fails on both passes.

> [B13, peaks on 135](../science/validation/transient/b13/pointes/README.md). The hourly restitution rhythm masks a 1% linepack dip. Both estimators fail on the 10% peak at the 60 s floor. The 300 s reference budget remains open.

> [B13](../science/validation/transient/b13/README.md) verifies separately the time-step estimators, inversions, and switches. Duplication remains the reference setting.
>
> [C12](../science/validation/nominations/c12-582/README.md) takes a nomination at 582 nodes, checks the cold reference case, and compares the fixed commands against transport constraints.
>
> [B14](../science/validation/transient/b14/journee.md) handles three requests on each of the networks 11, 40, and 135. Rejections, margins, and calculation completeness differ from [delay F1](../testing/temps-etude-f1.md). The [pressure reference case on network 11](../science/validation/transient/b14/pointe11.md) isolates the inlet command from precision tuning. The initial guess retains its rejections. The [peak with adaptive speed](../science/validation/transient/b14/pointe11-bis.md) passes twice at a margin of 0.111 bar at outlets 02 and 03. The pressure-only reference case maintains a deficit of 0.265 bar. The [service campaign for network 11](../science/validation/transient/b14/service11.md) accepts a linear speed profile on station CS02. The three variants pass twice through the HTTP router of the benchmark.
>
> The [start-up control](../testing/etude-b14.md) publishes the engine verdict with four dimensionless deviations. Its absence remains visible in old archives and interruption logs.
>
> [D09](../testing/continuite-d09.md) prepares the engine fingerprint before service startup. The computation cost remains included in the restart.
>
> The SQLite 5 schema links the [D07 certification](../testing/connecteurs-d07.md) to original decisions. The [acceptance test E07](../testing/deploiement-e07.md) distinguishes transitions between versions 4 and 5.
>
> [B14](../science/validation/transient/b14/equilibre-initial.md) retains the station unknowns for the initial control on a steady-state start. The step solver and thresholds remain unchanged.
>
> [C12](../science/validation/planning/c12-prefix.md) isolates the restart of the common hydraulic prefix behind an inactive default compilation option.
>
> [D02](../science/validation/series/d02-dynamic/README.md) separates on a dynamic network the preparation of measurements, sealing of predictions, and reading of reserved pressures.
>
> [C12](../science/validation/nominations/c12-day582/README.md) submits the network compression at 582 nodes to the maintenance and redistribution control over a day.
>
> [C05](../science/validation/transient/c05/reserve/README.md) compares a network parcel reserve against reference cases without reduction and with 256 places per pipe. Pressure limits remain opposing.
>
> [R05](../science/validation/transient/r05/pipe/README.md) tests a coupled reservoir with a pipe featuring volume and inertia, on an exact trajectory followed by an acoustic perturbation. Seven controlled trajectories, first contact at 5,400 s at the three stockage resolutions. The [maintenance with feedback](../science/validation/transient/r05/pipe/day24/README.md) reaches 24 hours on three meshes with restart after contact at 5,400 s and return to the two initial inventories.
>
> The [comparison control C10](../testing/transport-plan-c10.md) conditions the cost deviation against past observed data, client deliveries, and initial inventory maintenance. On the [49-hour continuous reference case](../science/validation/planning/plan49.md), the 1,421 hourly mass flows and 17,052 pipe flows are consistent between the two runs. The price remains unavailable. The 49-hour comparison check verifies the fingerprint of the ratio, service indicators, and inventory consistency prior to display.
>
> [C08](../science/validation/nominations/c08/active/README.md) distinguishes the effect of reinforcement and power loss during a failure at a two-machine station.
>
> [B14-BIS](../science/validation/transient/b14/calibrage.md) distinguishes steady-state command search from replay on a daily basis. The 135-node public network preserves its energy laws.
>
> [B14](../testing/etude-b14.md) displays pressure and station commands from each study prior to sending the registered file. For B14-SERVICE, the peak at 11 shows the hourly speed of CS02 in tr/min. The service receives instructions in revolutions per second. The [replay of the three 11-day folders](../science/validation/transient/b14/service11.md) checks the CS02 speeds at the 864 end-of-step points and rejects the two historical campaigns.
>
> The [F1 reconciliation](../testing/temps-etude-f1.md) compares the nine paths in the navigator against two reference calculations, including rejections and delays. An [independent resolution of station 4](../science/validation/transient/b14/station40.md) controls six operating points over the three 40-node days.
>
> [C11](../science/validation/planning/c11-service.md) integrates each client flow into the accepted hydraulic stages. A fuel-free diversion requires consistency between station state and station report. A missing or non-comparable delivery prevents announcement of an economy. The [GasLib-40 benchmark](../science/validation/transient/b14/choix40.md) applies this principle at two station speeds for the same demand.
>
> The [B14 withdrawal control](../science/validation/transient/b14/nomination135.md) starts from the 105 XML flows before examining the 135-node network commands. The [power limit](../science/validation/transient/b14/power135.md) excludes active compression against the 29 published laws in the benchmark conditions. The [synthetic copy days](../science/validation/transient/b14/drive135-jour.md) run twice with a different consumption law at station 2. Rejections on published data remain.
>
> The [guided session E01](../testing/formation-e01.md) provides commands for both roles and their debriefing on a single offline console.
>
> The [replay B14 alignment](../testing/etude-b14.md) compares the three file variants against the effective request in the calculation folder. Several matches leave the variant indeterminate. The cross-check of files B14 and B14-BIS on the 40-node network enforces consistency between archived profiles. The [restart on empty catalogue](../testing/passation40/grille-operateur.md) verifies the uploaded report and the three result and archive pairs without substituting for human decision-making.
>
> The [workflows](../testing/parcours-etude.md) group feasibility studies, transport plan, network, and archives. Reading pressure values distinguishes network bounds from nomination requirements. Since the verdict, the link to the day remains accessible after folder restart. On day 11, [enhanced precision](../testing/etude-b14.md) is an explicit option in the v1 reference case. The folder alignment must distinguish between the two precision levels.
>
> The [closure control R03](../science/validation/transient/isolation-r03.md) imposes a pressure wave whose formula provides both the crossing date and the mass to isolate. The [regulation reference](../science/validation/transient/b05/regulateur-r03.md) detects two mode changes within the analytically verified intervals across five step-and-cell pairs.
>
> The [driving train control](../science/validation/stations/entrainements-r04.md) compares station imports against GasLib-4197 and 582 catalogue measurements and the limiting case of 135.
>
> The [24-hour study review](../testing/passation40/grille-operateur.md) distinguishes between observing the second engineer's actions and comparing measurements with the three folders.
>
> The [re-examination of D05 losses](../testing/incidents-d05-pertes.md) separates a loss below threshold from a loss without an admissible reference. Locations are recorded at the first emission.
>
> The [acceptance test D10](../testing/recette-d10.md) verifies that restart D09 restores the lost time interval and the active network and correspondence versions.
>
> The [interval E08 control](../science/validation/hydrates-e08/inversions/README.md) establishes two inversions between NIST series without adjusting the model.
>
> The [volumetric density control E03](../science/validation/special-gas/e03/precision/README.md) distinguishes between the non-regression threshold and the laboratory-published uncertainties.
>
> The [comparison report](../testing/etude-b14.md) links the observed node, the two pressures, and their maximum deviation to a common published instant.
>
> [The validation matrix](../science/validation/README.md#types-of-evidence-and-scope-of-acceptance-tests) separates analytical proofs, convergence, other code, laboratory, and instrumented network. A05 also controls the separation of calibration and validation on synchronized series. No complete instrumented network is retained.
>
> B01 extends the tables to the API and to the interface with measurements on GasLib-135. The rejection of GasLib-39 remains. B02 crosses the four slope breaks of [C5 in adaptive mode](../science/validation/transient/b02-c5-pressure-slope.md) with four rejections. [B03](../science/validation/transient/b03-c4-station-restart.md) brings C4 down to four rejections. The switching instants remain sensitive to the time step. The [benchmark B05](../science/validation/transient/b05/README.md) covers three grids, Cha09, and two passive networks using a second code. It lacks an independent reference over 24 hours with active facilities. B07 provides the [reservoir integrity calculation](../science/model/11-reservoir.md) in Rust and HTTP, without network feedback.
>
> [B04](../science/validation/transient/b04-conditional-events.md) restores the unresolved intervals at the end of the calculation and of the flow, including if the solver terminates. An internal reference case without confirmed crossing triggers no action.
>
> [B06](../science/validation/stations/b06.md) tracks flows and margins prior to reduction. Tests cover free, generic, and detailed stations, as well as saturation distribution. The [re-read of the three days of 40](../science/validation/transient/b14/r04_station40.md) checks 19,872 margins and 25,056 withdrawals. This network does not contain a distinct pressure regulator. The [pressure-calculated closure](../science/validation/transient/r03-web/reproduction.md) recovers the three closure decisions and three maintenance actions. The pressure criterion remains failed. The [initial balance](../science/validation/transient/README.md) now publishes pipeline inventory from density profiles, without deriving it from the first time step.
>
> [B08](../testing/network-editor-b08.md) adds network editing by layers and sustainable revisions. The graphical reference serves for connectivity diagnosis. Restart R01 verifies from the screen two pressure errors, creation, modification, then return to SI tables and reopening of the revision.
>
> [B09](../testing/transient-timeline-b09.md) preserves the UTC origin and declared source within the folder. Operations, profiles, and acceptance tests use physical elapsed seconds.
>
> [B10](../testing/transient-analysis-b10.md) links crossing diagnostics, constraints, time views, and machine trajectory. Out-of-grid values from balances are separately identified.
>
> B11 assigns the steady state and NoVa search to `gazflow-study`. The [service tests](../../back/crates/gazflow-server/tests/stationary_service.rs) compare values, fingerprints, and rejections across both GasLib-11 nominations. The [SQLite queue](../testing/campaigns-b11.md) reconstructs interrupted trajectories from frozen inputs and compares blocks, including steps outside the grid. [B12](../architecture/adr/b12-campagnes.md) retains the campaign HTTP client after local testing of both campaigns.
>
> [C01](../science/validation/h2-binary-thermophysics/README.md) compares GERG and HEOS against 391 density and nine wave speed measurements. Deviations from published uncertainties remain visible. GERG remains the default model. [C06](../science/validation/nominations/c06/README.md) separates optional mixed classification and physical replay. The five R09 comparisons are identical with HiGHS, without it, and in case of unavailability. The historical statuses below remain unchanged.

>
> [D02](../testing/estimation-d02-results.md) compares robust estimation, causal window, and persistence on analytical acceptance test R12. Replay detects biases, losses, and old pressures, and preserves the result after restart. Validation on instrumented network remains open.

## 0. Rules for implementation agents

1. **Docker mandatory** (`AGENTS.md`). If `docker compose` fails to create its network, use from `gazsim/`:
   ```bash
   docker run --rm --network host -e CARGO_HOME=/usr/local/cargo -e OMP_NUM_THREADS=1 \
     -v "$PWD/back:/app" -v "$PWD/docs:/docs" \
     -v gazflow-ipopt-cargo:/usr/local/cargo/registry -v gazflow-ipopt-target:/app/target \
     -w /app gazflow-ipopt:latest cargo test --workspace
   ```
2. **Test first.** Every task that corrects a finding in `A-…` begins with a test that fails for the reason described in the audit. If the test passes immediately, the finding is false or misunderstood: stop, record it in `audit-2026-12.md` (status column), do not "correct" it.
3. **Do not trust existing tests as proof of physical correctness:** they all pass on a faulty engine. A test re-implemented from old code is rewritten with an independently calculated expected value (closed-form formula or oracle).
4. **No physical constant or standard formula memorized.** Each constant must be annotated with its source (standard, article, data file). Formulas marked "copy from source" in the plan are copied, with source cited.
5. **No tolerance widening to pass a test.** A threshold changes only with a written justification in the validation case sheet.
6. **No environment variable, no threshold by network size, no dataset identifier** in `gazflow-core`.
7. **A work package = a branch = a fusion request**, with: code, tests, documentation of the work package, update of the validation matrix, update of the status in this file.
8. **Definition of "completed"** for any work package: (a) acceptance criteria in continuous integration; (b) `cargo clippy --workspace -- -D warnings` properly implemented; (c) the "Documentation" section of the work package written and reviewed against the code; (d) no `TODO` without a ticket; (e) `A-…` observations treated and marked in the audit.
9. **Placement of tests**: follow plan §8.1 (stages T0 to T10, three speeds). Each work package delivers its tests to the lowest stage possible, one sentinel test based on an audited observation, boundary tests and differential tests relevant to it. The "Acceptance" sections below provide the minimum; they do not list all tests.
10. In case of doubt about physics or unexplained discrepancy with an oracle: stop and trace back the issue, with the minimal case that demonstrates it. Do not add heuristics.

## 1. Order and dependencies

```
L0 ──► L1 ──► L2 ──┐
        │          ├──► L4 ──► L5 ──► L6 ──► L7a ──► L8a ──► L8b ──► L7b
        └──► L3 ───┘     │      │      │
LV (dès L1, en continu) ─┴──────┴──────┴──► alimente tous les lots
                                L5 ──► L9 ──► L10
                         L4 ───────────────► L11 (peut commencer après L5, se termine après L9)
                                                    L12 (dernier)
```

Parallelizable: L2 ∥ L3 ∥ LV after L1; L9 ∥ L6 after L5; L11 (contract portion) from L4 onwards.

| Lot | Title | Size |
|---|---|---|
| L0 | Truthfulness of existing components | S |
| L1 | Core foundations | M |
| LV | Validation infrastructure and oracles | M, continuous |
| L2 | Gas: composition, EOS, transport, calorific value | M |
| L3 | Data: typed network model, complete GasLib, strict import | L |
| L4 | Steady-state isothermal, passive components | L |
| L5 | Active components and compression stations | XL |
| L6 | Euler transient isothermal | XL |
| L7 | Thermal effects | L |
| L8 | Gas quality and energy | L |
| L9 | NoVa, N-1, capacity | L |
| L10 | Calibration | M |
| L11 | API v2, exports v2, front-end, Workproba | L |
| L12 | Removal of the old core, performance, closure of documentation | M |

---

## L0 - Truthfulness of existing components

**Objective.** Without altering the physics of the old core, eliminate false assertions and misleading verdicts during the project duration.

*Paths of the old engine 0.2.x, status as of December 24, 2026.* The files cited in this section (`continuation.rs`, `compressor_loop.rs`, `trr154.rs`, `nova_capacity.rs`) no longer exist in the tree, as the old engine has been retired. `newton.rs` and `contingency.rs` exist today under `back/crates/gazflow-core/src/` (`steady/`, `nova/`), but the line numbers cited are no longer valid.

**Tasks.**

1. `SolverResult`: Add `converged: bool` and `demand_scale_achieved`, populated wherever a `Ok` is built (`newton.rs`, `continuation.rs`, `compressor_loop.rs`).
2. N-1 (`contingency.rs:168`) and capacity (`nova_capacity.rs:82,99`): A non-converged or partial-load case is classified as "unresolved"; it is never marked as "held" or "feasible". (A-C3)
3. `trr154.rs:859`: Remove `assert!(max_rel > 0.05)`. Rename tests "validation" to "smoke". (A-M24)
4. Documentation:
   - `limitations.md` §3.1, `equations.md` §4.8, `README.md`: Remove "proven feasible" for `mild_618`; state that the Pyomo model uses the old law. (A-C9)
   - `limitations.md`: Add a new section at the beginning titled "Known Defects (December 2026 Audit)" that links to the audit and lists A-C1, A-C2, A-C4, A-C8, A-M2, A-M7, A-M13, A-M14.
   - Correct the deviations in the document ↔ under audit code §4.
   - Header "replaced by core-v2 plan" on all four previous plans.
   - `README.md`: Header "engine under redevelopment, results 0.2.x indicative".
5. UI: Display "unresolved" when `converged` is false (map, simulation panel, N-1).

**Acceptance.** Tests: An N-1 case showing a non-converged scenario is marked as "unresolved"; capacity never returns `feasible_fraction` for a non-converged state. Text search: no occurrence of "constructive proof" or "proven" for `mild_618`.

**Out of scope.** Fix PR-78, `dragFactor`, the GasLib gas module in the old core: no, except if the switch (L11) exceeds acceptable thresholds; in that case, it would be a L0b work package.

---

## L1 - Core foundations

**Objective.** Define the working space, base types, and architectural safeguards. No physical models.

**Tasks.**

1. Transform `back/` into the working space (Section §6.1). Move current code into `gazflow-legacy` (solver, compressor, calibration) and `gazflow-server` (API, storage), without changing behavior; `gazflow-io` receives `gaslib/` and `import/`. The 468 + 5 tests must remain green after relocation. Adapt Dockerfiles, `docker-compose.yml`, scripts.
2. `back/crates/gazflow-core/src/units.rs`: Introduce new types (`Pressure`, `MassFlow`, `Temperature`, `Length`, `NormalVolumeFlow { value, reference }`, `ReferenceConditions`). Explicit constructors per unit (`Pressure::from_bar_abs`, `from_bar_gauge(p, p_atm)`); no implicit conversions.
3. `options.rs`: `ModelOptions` (EOS, friction law, convective term, thermal term, quality, reference conditions) and `SolverOptions` (tolerances, iterations, integrator, time step control). Serializable, with default values documented field by field.
4. `result.rs`: `Solution`, `SolveError`, `SolveStatus`, `ModelStamp` (Section §5 and §6.2 plan).
5. Generic scalar: implementation of trait `Real` for `f64`, for a dual scalar (Jacobian) and for a dual vector of order 2 (Hessian of the NLP, lot L9: one pass over the element's Lagrangian). Create `num-dual` or equivalent, to be evaluated; criterion: derivatives with respect to local element variables (ten, more for a station), on stack, without allocation. `min`, `max` and projection are defined on these types by selecting the branch based on value (Newton semi-smooth, D7). Element trait: `residual<R: Real>(…)` (equation form) and, for components with complementarity, `constraints<R: Real>(…)` (constraint form for the NLP, Section §4.4). Both forms are declared at this lot, even empty. Adaptation function `lift(valeur, dérivées partielles, arguments)` to inject into a `Real` the result of an external function in `f64` (EOS).
6. `linalg.rs`: trait `SparseSolver` (symbolic analysis, numerical factorization, solution, reusability) with an implementation of `faer`. Minimal benchmark on a saddle-type matrix (incidence + pipe blocks) of 10⁵ unknowns to verify filling.
7. Safety guard: test or lint that fails if `gazflow-core` references `std::env`, `std::fs`, `tokio`, `axum`.
8. Continuous integration: `cargo test --workspace`, clippy, a separate target `validation` (lot LV) and a target `bench` (`criterion`) whose results are archived; a regression of more than 20% on a monitored benchmark causes the target to fail (D14).

**Acceptance.** Compiled workspace; legacy tests passed; guard test; unit tests for unit conversions (round-trip, barg ↔ bar with explicit atmospheric pressure).

**Documentation.** `docs/architecture/overview.md` rewritten; `docs/architecture/adr/` created with D1 to D12 (one short file per decision: context, decision, consequences); `docs/science/model/00-conventions.md`; `AGENTS.md` (truth sources, Docker command).

---

## LV - Validation infrastructure and oracles (continuous)

**Objective.** Have reproducible external oracles before implementing the physics.

**Tasks.**

1. `back/oracles/`: one image per tool, fixed versions.
   - `coolprop` (Python): generates property tables on a grid (p, T, composition).
   - `pandapipes` (Python): solves networks described in a neutral exchange format.
   - `gasmodels` (Julia, GasModels.jl + Ipopt): steady-state feasibility.
   - `morgen` (Octave): transient benchmarks, if license and execution permit; otherwise, digitized data from articles with source.
2. **Neutral exchange format** `validation-case/v1` (JSON): network, gas, closure laws, boundary conditions, results. Converters from this format to each oracle. GazFlow reads the same file: the comparison depends on no GasLib parser.
3. Before any comparison, check in the tool's documentation which EOS and friction laws it provides, and record them. If the tool does not offer a GazFlow law, GazFlow implements the tool's law (lots L2, L4) for comparison.
4. Versioned reference files in `docs/science/validation/cases/<cas>/`: input, oracle output, fingerprint (tool, version, date, command).
5. Rust harness: `gazflow-core/tests/validation/` loads a case, solves it, compares field by field, writes a report. Script that regenerates `docs/science/validation/README.md` (matrix: case, level V1–V4, oracle, threshold, measured deviation, status).
6. Property tests (`proptest`): generator of small networks (trees, loops), invariants listed in sections §8 and §8.1 (stage T5).
7. `testkit`: creates a shared educational network used by all lots (section §8.1, rule 9).
8. Three test speeds (`rapide`, `validation`, `nocturne`) hardcoded in scripts and continuous integration; duration of `rapide` measured and capped at 60 s.
9. Targeted mutation: `cargo-mutants` configured on a list of files (pipe law, compression thermodynamics, complementarity, box scheme); report attached to the merge requests for lots L4, L5, L6.
10. Transient benchmarks: collect reference statements and curves (triangular network of Osiadacz; a long pipe from literature; TRR154 data already in `docs/testing/corpus/external/transient/`). For TRR154, identify **in the source** the model, EOS, friction law, and units of the `.state` and `.bcd` files (A-H3).

**Acceptance.** `scripts/validation.sh` executes all available cases and produces the matrix. At least: 6 V1 cases written (expected red until L4 exists), CoolProp table generated, one pandapipes case on a 3-node network compared against its analytical solution (self-validation of the oracle).

**Documentation.** `docs/science/validation/README.md` (method, levels, alignment rule of closure laws); one sheet per case.

---

## L2 - Gas

**State.** Implementation of lot L2 with NIST oracles, viscosity measurements, and ISO examples. The limitations of HEOS, table domains, and references are documented case by case in the [validation matrix](../science/validation/README.md).

**Objective.** Accurate gas properties based on a single reference equation of state. Covers A-C8, A-M8, A-M9, A-M10.

**Tasks.**

1. `gas/composition.rs`: 21 components based on GERG-2008, strict normalization (error if Σ deviates from 1 beyond a tolerance, no silent renormalization), molecular weight. Pre-tuning **correctly named**: `methane_pur` (= G20 from EN 437), `G25`, representative gases H and B with cited source, H₂ mixtures. Remove current "G20".
2. `gas/eos/`: treatment of `Eos` (Section §4.1 plan).
   - `Gerg2008` via crate `aga8`: verify what it exposes (Z, c_p, c_v, speed of sound, Joule-Thomson, enthalpy); complete if necessary from Helmholtz energy. Analytical derivatives `∂ρ/∂p`, `∂ρ/∂T` if available, otherwise central finite differences with justified step and error test.
   - `PseudoCritical { p_c, T_c, M, forme: Papay | AgaLineaire }`.
   - `IdealGas`.
   - Remove PR-78 and the mixture band.
3. Performance (Section §5.3 plan): the EOS returns values **and** partial derivatives in `f64`.
   - Benchmark: cost of a direct GERG call (Z, derivatives, thermodynamic properties) for 1, 5, and 21 non-zero components.
   - `gas/table.rs`: operating regimes from Section §5.3 plan: table 1-D in pressure (isothermal), bicubic in (p, T), simplex-based mixture tables; constructed on demand with caching; maximum error against direct evaluation tested on fine grid (< 1e-6 relative on Z). Interpolant regularity **C²** (exact Hessian); C¹ extension outside range; derivatives returned are those of the interpolant (test: central finite differences on table = derivatives returned).
   - No re-linearization during solution: the residual always uses the retained model, continuous.
   - The operating regime used is written in `ModelStamp`.
4. `gas/transport.rs`: viscosity. Lee-Gonzalez-Eakin for natural gas; for H₂, > threshold; select a documented mixing method and validate against CoolProp; the threshold and expected error are specified in the documentation.
5. `gas/calorific.rs`: ISO 6976, 21 components, adjustable combustion and metering references; PCS, PCI, Wobbe, relative density, in molar, mass, and volumetric bases. Tables copied from the standard, source cited.

**Acceptance.**

- V2 : Z, ρ, c_p, μ_JT, speed of sound, isentropic exponent on grid p ∈ [1 ; 250] bar, T ∈ [250 ; 350] K, for pure methane, two natural gases, 10 %, 20 %, 50 %, 100 % H₂, against the **first reference** (outputs from the NIST implementation of AGA8/GERG-2008, ISO 20765-2 tables): < 1e-6 relative. CoolProp is used for cross-validation; a discrepancy with CoolProp is explained (it does not apply GERG-2008 exactly to mixtures), not "corrected".
- Examples from ISO 6976 reproduced.
- Viscosity: the oracle must be determined (CoolProp does not necessarily cover mixtures); in absence, published experimental data, source cited, tolerance set based on dispersion.
- ρ(H₂) is continuous and differentiable on [0; 100]% (above threshold).
- Non-regression test of A-C8: no longer relevant after removal of PR-78; the test verifies that no path calls it anymore.

**Documentation.** `docs/science/model/01-gas.md`: available EOS and when to use them, validity domain of GERG-2008 (ranges from the standard), viscosity method and error, calorific power references; table of pre-tuned gas settings with composition and source. `docs/contracts/gas-presets.json` updated.

---

## L3 - Data

**Objective.** A typed network model and parsers that do not guess. Handles A-M2, A-M7, A-M11, A-M12, A-M16.

**Tasks.**

1. `network/`: `Network { nodes, elements, gas_sources }`. `Element` is a `enum`: `Pipe`, `ShortPipe`, `Valve`, `CheckValve`, `Resistor { zeta | perte_fixe }`, `Regulator`, `CvValve`, `CompressorStation`. Each variant has only its physical fields. Nodes: altitude, technical pressure bounds, type (inlet, outlet, internal), and for inlets: composition or gas data, temperature.
2. `network/validate.rs`: diameter, length > 0, roughness < D, finite values, unique identifiers, no self-loop, connectivity, presence of at least one pressure condition per component for simulation. Each error names the object and the field.
3. For GasLib `.net`, read **all** relevant fields. These include inlet gas data (`normDensity`, `molarMass`, pseudocritical properties, `gasTemperature`, `calorificValue`, heat capacity coefficients), pipe `heatTransferCoefficient` and `pressureMax`, resistor `dragFactor` as ζ, control valve fields (inlet and outlet losses, minimum and maximum differentials, internal bypass) and station fields (losses, cooler, pressure limits). Use a comprehensive unit table with **unknown unit = error**.
4. GasLib `.cs` covers turbocompressors (head **and efficiency** maps, surge, choke), reciprocating compressors, drives (maximum power, consumption) and configurations (stages in series, units in parallel). Base the implementation on the format documentation (Schmidt et al., *GasLib - A Library of Gas Network Instances*, 2017, and the XML schema supplied with the data). Correct `m_cube_per_s`.
5. GasLib `.scn`: generate a `Nomination` that distinguishes for each boundary: fixed flow, flow bounds, pressure bounds. **Do not** convert bounds into values (no "midpoint of bounds"), do not select an anchor. The simulation then requires an explicit pressure condition (D10); NoVa uses the bounds as-is.
6. Slice A-H2 (normal GasLib conditions) from the source and write it into `00-conventions.md`. The conversion via `normDensity` (Section §3.2) makes the core independent of response; it is used for comparisons with third-party tools.
7. Import GeoJSON / CSV / Shapefile: identifiers preserved as strings (beyond `"12.0"`), mandatory units specified in the mapping file (absolute or relative pressure declared), length calculated from geometry if missing (geodesic, coordinate system read from `.prj` or declared), no silent default values: a missing field is either filled with a default value **declared in the mapping file** or results in an error. Import report listing what was applied.
8. `Network` ⇄ `validation-case/v1` converter (work package LV).

**Acceptance.**

- GasLib-11, 24, 40, 135, 582, 4197 load without warning or default values; test of instantaneous field reading (gas input, ζ of resistance in GasLib-582, an efficiency map, a piston compressor).
- Faulty corpus files (`docs/testing/corpus/synthetic/topo-errors/`): named errors.
- A `.net` with an unknown unit fails.

**Documentation.** `docs/architecture/data-model.md` (typed network schema, GasLib field → internal field mapping, units). Updated import guide (mandatory units, import report). Completed `00-conventions.md`.

---

## L4 - Isothermal steady state, passive components

**Objective.** The core: assembly, Newton method, pipes, shortPipes, valves with fixed state, resistances. Handles A-C2, A-M1, A-M5, A-M6, A-M26.

**Tasks.**

1. `assembly/structure.rs` (D13, Section §5.1): contraction of elements without loss and reconstruction of their flow rates; components; structural rank and named diagnosis (Dulmage-Mendelsohn). Tests: three shortPipes loop (null circulation detected); two pressures imposed on the same contracted group (named error); island without pressure condition (named error); closed valve isolating an outlet with non-zero demand.
2. `assembly/`: unknown numbering, residual, sparse Jacobian via automatic differentiation of element equations, scaling, interface with `TimeTerm::{Steady, Implicit { dt, etat_precedent }}` (D4) even though only `Steady` is implemented here. Deterministic parallel assembly (pre-allocated placements). Generic test: automatic Jacobian versus finite differences for each element type.
3. `elements/pipe.rs` uses the single-cell equation in §4.2 of the plan. **One cell per pipe by default**, with optional refinement by maximum cell length. The cell uses exponential fitting for gravity (plan §4.3). L6 adds the time term to **the same equation**. The mean-pressure expression avoids 0/0. For friction, the routine returns `g(ṁ) = λ·|ṁ|` and supports Colebrook-White (fixed iterations, Clamond), Hofer, Nikuradse, laminar flow, a **C²** transition over `g`, and pipe efficiency.
4. `elements/`: `ShortPipe`, `Valve` (given state), `Resistor` (ζ and fixed loss). For ζ, module `|ṁ|` is regularized (`√(ṁ² + ε²)`, relative ε to reference flow, documented and tested value, no measurable effect above 1e-6 of reference flow).
5. Boundary conditions: node with imposed pressure (flow computed), node with imposed flow. Verification D10 before solution (`IllPosed` otherwise).
6. `steady/newton.rs`: Newton method, linear search, relative criteria (Section §5.1), positive pressure floor on the time step, reuse of symbolic analysis, hot start. Dynamic detection of floating-point zones (Section §5.1, point 2), useful as soon as a closed valve isolates a zone with non-zero demand.
7. `steady/init.rs`: initialization via linearized network.
8. `steady/ptc.rs`: pseudo-transient continuation with fictitious nodal capacity (Section §5.1). It remains active after work package L6.
9. Benchmarks `criterion`: GasLib-135, 582, 4197 reduced to passive components, cold and hot cases.
10. Outputs: pressures, mass and normal flow rates, velocities, Reynolds numbers, λ, Mach number, physical warnings (velocity > declared threshold, Mach > 0.2: kinetic term neglect assumption questionable).

**Acceptance.**

- V1, at 1e-8 relative tolerance: horizontal pipe; inclined pipe (formula in e^s); hydrostatic column with zero flow; pipe with equal pressures at both ends (zero flow, no infinite values); Newton iteration forced toward negative pressure (floor acts); two pipes in series; two pipes in parallel (closed flow distribution at constant λ); three-node loop; dead branch with flow **exactly zero** behind an open valve (A-C2); laminar flow pipe; same pipe meshed with 1, 4, 32 cells using `IdealGas` (identical results).
- Friction law: λ versus tabulated values (Moody diagram); continuity and differentiability at junctions.
- Properties: invariance under arc reversal and node renumbering; mass balance at 1e-10.
- V4: pandapipes on GasLib-11, 24, 40, 135 **reduced to passive components**, aligned laws: 0.1% deviation in pressure and mass flow rate ṁ. Reduction rule, written in each case file: each station or regulator is removed and replaced by a prescribed downstream pressure and an upstream withdrawal equal to the flow computed by the oracle; the oracle tolerances are tightened before comparison.
- Robustness: 1000 random small networks converge from default initialization or return a justified `IllPosed` status.
- Zero diameter, NaN: rejected at validation, never encountered in the solver.
- Meshing: difference between 1 and 32 cells per pipe using GERG, measured on GasLib-135 and documented (justifies the one-cell defect or corrects it).
- Performance: targets from Section §5.3 for isothermal steady-state operation; Newton iterations at cold start ≤ 15 for the four passive GasLib networks.

**Documentation.** `02-pipe.md` (steady-state part: equations, friction laws and their domains, mesh, what is neglected); `07-numerics.md` (unknowns, scaling, Newton, criteria, pseudo-transient, status); case sheets V1.

---

## L5 - Active components and compression stations

**Objective.** Regulators, valves, Cv valves, complete stations, by complementarity. Handles A-C1, A-M3, A-M4, A-M13 to A-M18. This is the most risky lot: to split into three fusion requests (5a regulation, 5b machine only, 5c station and control).

**5a - Regulation.**

1. `elements/complementarity.rs`: functions `ncp_min(a, b)` and projection onto an interval, generic over `Real`, with scaling factor; function `mode_of(etat)` that links the operating mode to a solution (output, section §4.4).
2. `Regulator`: in service (complementarity: regulation, fully open, fully closed), forced bypass and forced closed as controls; projected form for setpoint flow and maximum flow; pressure drop in fully open state `Δp_ouvert(ṁ)` is **zero at zero flow** (ADR: rule for constant losses in GasLib; verify in the GasLib source the exact semantics of the regulator valve states, particularly the direction of flow in the bypass); optional inertia. `CheckValve`, `CvValve` (IEC 60534, formula copied from the standard, critical flow). Each component provides its equation form and constraint form (section §4.4). Fischer-Burmeister for globalization, `min` near the solution (section §4.4). For each component: truth table written in the documentation **before** the code, and a test per region and per boundary (including points where two branches coincide).
3. Robustness of the semi-smooth Newton: case study where multiple components switch during solution (each starts in the wrong mode); the result is independent of the initial mode.
4. Tests:
   - HP 70 bar → 30 km DN700 → regulator at 20 bar → outlet 8 Nm³/s: regulator flow = demand, upstream pressure = value from pipe equation (≈ 70 bar), step of 20 bar (A-C1).
   - Insufficient upstream pressure → open mode, downstream = upstream.
   - Negative downstream demand (reverse flow) → closed mode.
   - Cascade: regulator at 30 bar, then setpoint regulator at 35 bar → the second is open (A-M4).
   - Two parallel regulators with different setpoints: only one is active.
   - Two parallel regulators have the **same** setpoint. Zero droop produces a named error. With droop, the regulators share the flow equally.
   - Zone without demand behind a closed regulator: floating zone marked, no failure.
   - Component with both ends in the same contracted group: zero flow, signaled.
   - `p₂` between `p₁ − Δp` and `p₁`: the component opens (no deadband).
   - Valve with Cv: flow versus manual calculation in subcritical and critical conditions.

**5b - Machine.**

1. `elements/station/thermo.rs`: height, power, discharge temperature (section §4.5), with `κ` and `Z` from EOS at suction (no hard constants).
2. `turbo.rs`: evaluation of maps; velocity is an element unknown linked by `H_carte(Q₁, n) = H_ad(p₁, p₂)`; margins at pumping and choking (line interpolation, no exact equality). `κ` = isentropic exponent of the EOS; exact variant via enthalpy and entropy available (section §4.5).
3. `piston.rs`, `drive.rs`: GasLib format formulas, copied from source; fuel gas (`ṁ_s = ṁ_e − ṁ_carburant`, unknown is `ṁ_e`; node balances adapted and tested).
4. Tests: one point calculated manually for a GasLib-11 machine (Q₁, n → H, η, P, T₂); consistency between height ↔ rate direction; out-of-envelope point detected with named limit.

**5c - Station and control.**

1. Configurations (series, parallel), station losses, cooler, bypass, valve.
2. Control: setpoint plus written limits as margins, the most constraining one being zero (section §4.4, §4.5). High limits: replace the setpoint. Low limits (pumping, minimum speed): recycling if the station is equipped (recycling flow unknown), otherwise status "out of envelope". Setpoint below suction: bypass if present. Forced shutdown and bypass are control actions.
3. Outputs per station and per machine: mode, active equation, operating point, margins, power, fuel gas.
4. Tests:
   - Station with discharge setpoint on a simple line: `p₂` = setpoint, power consistent with manual calculation.
   - Unreachable setpoint (power): the power limit becomes active, `p₂` < setpoint, result signaled.
   - Reverse flow impossible (valve).
   - Setpoint below suction: bypass, never negative height laminating.
   - Flow outside the pumping line: recycling, or "out-of-envelope" naming the limit.
   - Minimum suction pressure achieved: it becomes the active equation.
   - Fuel gas: mass balance of the closed network including consumption.
   - Parallel station with an open bypass: no recirculation; the result is bypass or service according to the setpoint, never a loop at 10⁴ Nm³/s (A-H1).
   - GasLib-11, 24, 40, 135 complete with declared pressure conditions: convergence and envelopes respected.
   - GasLib-582: objective = **honest status** and diagnosis (components involved, active limits, worst equation). Record the result and confirm or reject A-H1.
5. V4: GasModels.jl on GasLib-40 and 135: a feasible point declared by GasModels is replayed in GazFlow simulation with its commands; discrepancies are explained by model differences (GasModels uses simplified laws: write these in the sheet).

**Documentation.** `03-elements.md`: for each component, complementarity condition, **complete truth table** (regions → mode), assumptions; `04-stations.md`: thermodynamics, maps, driving, fuel gas, control and limit priority, meaning of each output field. `limitations.md`: what is not modeled (startup dynamics, anti-pumping, etc.).

---

## L6 - Transient Euler isothermal

**Objective.** True hyperbolic model on any network, consistent with the steady state. Addresses A-C4 to A-C7, A-M19 to A-M25.

**Tasks.**

1. `transient/mesh.rs`: meshing by pipe (target cell length; at least 2 points), shared with the steady-state case.
2. Temporal term of the box scheme added to the cell equation of lot L4 (Section §4.3), activated by `TimeTerm::Implicit`; one flow rate per mesh point. Components: same equations as in steady state (algebraic). Very short pipes: one algebraic cell. Mesh chosen such that the monotonicity floor (`Δt ≳ Δx/(2c)`, exact bound copied from Kolb, Lang, Bales) remains below the minimum useful time step.
3. `transient/integrator.rs` (Section §5.2): Euler implicit; then BDF2 with variable step or TR-BDF2 (justified in ADR; requirements: L-stable, "stiffly accurate", as the system is algebraic-differential). Modified Newton: factorization preserved between iterations and between time steps, refactorization based on (convergence rate, step ratio, topology).
4. `transient/step_control.rs`: estimation of local error on differential components only (density and mean flow rate per cell), absolute and relative tolerances defined in `SolverOptions`, step rejection and restart, monotonicity floor, bounded step ratio, one uncontrolled Euler implicit step after each discontinuity, minimal step with explicit failure. Tolerance specific to the continuity equation (Section §4.3).
5. Boundary conditions and setpoints **in time series**: piecewise linear interpolation; ramps; the step occurs at breakpoint points.
6. Events: valve opening and closing (maneuver duration), station startup and shutdown, setpoint change. After an event: new contraction if topology changes, restart at order 1 with reduced step size. Components remain solved by complementarity at each step; a mode change during a step is considered a discontinuity for step control.
7. Initial state: steady-state result on the same mesh (transient residual null at first step with constant data), or provided state (verified and signaled if not in equilibrium).
8. Linepack: `M = Σ A·Δx·(ρ_i + ρ_{i+1})/2` applied **to all** pipes, including isolated ones; cumulative balance reported at each step.
9. Quasi-steady-state time series (`timeseries`): preserved as a separate study, clearly named; their linepack is no longer presented as a balance.

**Acceptance.**

- Equilibrium: 24 hours of constant data starting from steady state, deviation < 1e-9 relative.
- Mass: the discrete identity of the scheme used (Section §4.3) is verified at the continuity equation tolerance (1e-12 relative per step); cumulative over 24 hours, deviation below `nombre de pas × tolérance`. On pipe, tree, meshed network, with valve closure (trapped gas included). A distinct test per integrator.
- Manufactured solution: order observed in Δx ≥ 1.8; in Δt ≥ 0.9 (Euler) and ≥ 1.8 (order 2).
- Steady-state accuracy of the adjusted p² shape: horizontal **and** inclined pipe, `IdealGas`, result independent of Δx to 1e-10 and equal to the closed-form formula.
- Waves: arrival time of a small perturbation = L/c at mesh resolution; oscillation period without friction = 4L/c (one end closed, the other at imposed pressure), with order 2 integrator (implicit Euler dampens the wave: damping measured and recorded); rapid closure: overpressure = ρ·c·Δv (± numerical damping quantified).
- Orientation: results unchanged when the storage direction of any arc is reversed (e.g., A-C5); correct behavior with two imposed pressures on a tree structure.
- Consistency: a slow transient (variation over hours) remains close to steady-state sequences; the difference decreases when variation is slowed down.
- V4: Osiadacz triangular network and a long pipe from literature, pressure and flow rate curves; TRR154 GasLib-11 replayed **with the EOS and friction of TRR154** (A-H3): quantitative agreement objective, threshold set in the sheet after model source identification.
- Controlled step: on a demand step, the step size decreases then increases; the estimated error remains below tolerance.
- Parasitic mode: no mesh-to-mesh oscillation in `p` or `ṁ` after a step change; dedicated test with total variation criterion. Complementary test: forcing a step below the monotonicity floor triggers oscillation (hence the floor is correct), and the controller rejects this step.
- Inversion of flow direction and zero flow during transient: no infinite value, mass conserved.
- Performance: targets from §5.3; number of numerical factorizations per step < 0.3 on average over a 24-hour slow scenario.

**Documentation.** `02-pipe.md` (transient part: equations, convective term and when it is counted, box scheme, p² form and justification, properties demonstrated by which tests); `07-numerics.md` (integrators, step control, events, step rejection); V3 and V4 sheets; `limitations.md` (uncovered regimes: flow near sonic, rupture).

---

## L7 - Thermal

**7a - Steady state.**

1. `thermal/`: temperature profile per pipe (§4.6 plan, form without division by ṁ), enthalpy mixing at nodes (injections included, common enthalpy reference), isenthalpic expansion in laminating devices, pumping and cooling station components.
2. Solution of the upstream linear system with fixed flows; fixed-point loop with hydraulics (criteria on T and p, damping, continuous weighting of arcs with nearly zero flow, explicit non-convergence status, number of iterations in the result).
3. Data: `T_sol` (by network or by pipe), `U` (GasLib or declared), inlet temperatures.

**7b - Transient (implemented after work package L8b).** Temperature transport with gas and relaxation to the ground: temperature is carried by the quality tracking lots (L8b), avoiding a second transport scheme. Ground thermal inertia outside the boundary (U constant).

**Acceptance.**

- Pipe only without Joule-Thomson effect: `T(x) = T_sol + (T_0 − T_sol)·exp(−π·D·U·x/(ṁ·c_p))` at 1e-6 (c_p constant).
- Expansion of a pressure regulator: ΔT versus `h` constant calculated by CoolProp.
- Mixing of two flows: closed enthalpy balance at 1e-10.
- Global energy balance of the closed network (inlets, outlets, heat exchange with ground, compression).
- Thermal model deactivated ⇒ results identical to L4/L5 at the bit level.
- Mesh convergence on a case with marked Joule-Thomson effect.
- Arc with zero flow and arc whose direction reverses between two iterations: the fixed-point converges.

**Documentation.** `05-thermal.md`: equations, assumptions (U constant, ground at given temperature), coupling and its criterion, expected effect on pressure drops (order of magnitude on a typical case), what is missing (ground inertia, hydrates).

---

## L8 - Gas quality and energy

**8a - Steady state.** Composition by inlet; upstream mixing system in molar flows; fixed-point iteration with hydraulics (and thermodynamics); derived quantities per node (PCS, Wobbe, relative density, H₂); energy nomenclature at outlets.

**8b - Transient.** `quality/batches.rs`: stack of slices per pipe in mass coordinate (mass, composition, then temperature at lot L7b), fed by end-flows of the box scheme (mass of lots equals pipe linepack, verified by test), perfect mixing at nodes, merging of adjacent slices nearly identical (documented criterion). Flow direction reversal managed.

**Acceptance.**

- Mixing of two inputs in a Y junction: downstream composition and PCS versus manual calculation.
- Meshed network: closed constituent balance at 1e-10.
- Transient: a composition front arrives at `∫ v dt = L`; no numerical spreading (the front width remains that of the inlet); mass of each constituent is conserved.
- Inversion of flow rate during transit: the front is restored.
- Energy nomination: adjusted volumetric flow rate when local PCS changes; delivered energy = nomination.
- Hydrogen injection at an inlet: hydrogen fraction and Wobbe index at each outlet; pressure drops are recomputed with local composition.
- Uniform composition ⇒ results identical to the case without quality tracking.

**Documentation.** `06-quality-energy.md`: mixture model, tracked in batches and its fusion rule, calorific power references, energy nominations, limits (no axial diffusion, perfect mixing at nodes).

---

## L9 - NoVa, N-1, capacity

**Objective.** Redo the core studies. Treat A-C9, A-C10, A-M12, A-M27 to A-M29.

**Tasks.**

1. `nova/nlp.rs`: formulation of the plan §4.8 built on the assembly (same equations), bounded variables controls, phases 1 and 2. IPOPT with exact Jacobian **and Hessian** (dual vector order 2, element-wise assembly); scaling; sparse structure provided once; multiple deterministic starts (seed in options), the first being the simulation solution with default controls.
2. Organs: free controls ⇒ operating domains instead of setpoints (plan §4.8), provided by each organ's constraint form; setpoints derived from the point. Remaining complementarities (valves) are relaxed (`a ≥ 0`, `b ≥ 0`, `a·b ≤ τ`); τ is reduced in steps until a final value is reached relative to the acceptance tolerance; the validator (task 3) evaluates using exact equations. Truly discrete states are fixed by scenario; `nova/enumerate.rs` traverses a bounded set of combinations (decisions `.cdf`, station configurations) and stops at the first feasible point verified.
3. `nova/verify.rs`: independent validator in two steps (plan §4.8). Input: a point and its controls. (1) Core simulation with these controls, started from the point; the pressure condition is imposed on a designated boundary, and the computed flow rate must recover the nominal flow rate within the declared tolerance. (2) Check of all bounds and envelopes on the result. Only this validator produces `Feasible`.
4. Verdict and report: per boundary, nominal flow and honored flow; nodes with imposed pressure and their flow; active bounds; margins; for `NotFound`, the best phase point in stage 1 and the most violated bounds, presented as **indices**, not as established causes.
5. Capacity by outlet: search over flow fraction; each evaluation is a complete NoVa verified; the monotonicity hypothesis is stated and tested.
6. N-1: contingencies = every pipe, valve, regulator, station, station machine, inlet. Each case is either a NoVa (adjustable controls) or a simulation with fixed controls, chosen by the user; the mode is written in the result. Isolated components are detected and reported as such. All controlled bounds (upper and lower). Parallelism without shared state; results are identical regardless of the number of threads.
7. (Performed on December 24, 2026: `scripts/nova/nova_pyomo.py` no longer exists in the repository.) Remove `scripts/nova/nova_pyomo.py` or rewrite it in the `validation-case/v1` format with the v2 pipe law, as a second independent model (to be decided based on GasModels.jl contribution).

**Acceptance.**

- Benchmark case with known solution: a line with a station; the nomination holds if and only if the setpoint exceeds a computable threshold; NoVa finds the threshold.
- A re-played `Feasible` simulation yields identical pressures at 1e-6 and no violated bounds.
- GasLib-11: both demonstration nominations receive a verdict that no longer depends on an arbitrary anchor.
- GasLib-40, 135: feasibility agreement with GasModels.jl on provided nominations, or explained discrepancies.
- GasLib-582 `mild_618`: verdict **re-established** with v2 law; regardless of its value, it is written with its proof level.
- Deterministic N-1; a case that isolates an outlet is reported as "isolated", not "non-converged".

**Documentation.** `08-nova.md`: formulation, control variables, exact meaning of each verdict, what the verifier guarantees, what a local search cannot conclude; interpretation guide for the report; `docs/personas/ingenieur-reseau.md` updated.

---

## L10 - Calibration

**Objective.** Restore balance without expanding the scope. Addresses A-M30.

**Tasks.** Fit bounded parameters in logarithmic form, using pipe efficiency or roughness by pipe group. Require a unit, type (absolute or relative), timestamp and standard deviation for each measurement. Fit several times jointly (one steady state per time point or a transient simulation). Normalize residuals by the standard deviation. Compute the Jacobian using core sensitivities (exact derivatives), without finite differences. Report parameters, covariance, confidence intervals, conditioning, **separate** statistics for pressures and flows, and an identifiability warning when there are fewer independent measurements than parameters. List rejected rows and never silently ignore them.

**Acceptance.** Twin experiment: synthetic measurements generated by the kernel with known roughness and known noise; parameters are recovered within their confidence interval; a non-identifiable case is signaled.

**Documentation.** `docs/science/model/09-calibration.md`: objective function, statistical assumptions, reading confidence intervals, limits.

---

## L11 - API v2, exports v2, front, Workproba

**Tasks.**

1. Contract: `docs/contracts/openapi-v2.yaml` is written **before** the code (may start after L4). Principles: every calculation request involves `model_options` and `solver_options` (or a named pre-tuning, developed in the response); every response includes `status`, `model_stamp`, explicit units and reference conditions; absolute pressures with a field indicating this; flow rates in kg/s **and** in normal volume with its reference; energy when quality is active.
2. Routes v2: steady-state simulation, transient simulation (HTTP and WebSocket), NoVa (validation, capacity, comparison), N-1, calibration, network (reading, editing, import), exports. `/api/compressor/map-mode` and all global tunable settings disappear: options are per request.
3. Exports `gazflow-export/v2`: same principles; existing exports v1 remain readable and are marked "model 0.x, not comparable".
4. Front: TypeScript types generated from OpenAPI; display of status, mode of each component, active equation, station margins, temperature and quality when computed; mandatory input of pressure condition for simulation; transient reader connected to the new flow. The GasLib-11 demonstration (day / peak) is re-implemented on NoVa v2.
5. Workproba: adapt the client to contract v2 (compact verdict, `run_id`, stamp).
6. Switch: `/api` v1 removed when the front and Workproba are on v2.

**Acceptance.** Integration tests on each route; contract tests (responses conforming to OpenAPI); front-end tests; end-to-end replay of the demonstration walkthrough in the browser.

**Documentation.** `docs/architecture/api-v2.md`, `export-contract.md` v2, migration guide v1 → v2 (renamed fields, units, changes in direction), `README.md` (interface, use cases), `docs/quickstart.md`, `docs/personas/ingenieur-reseau.md` §8.

---

## L12 - Removal of the old kernel, performance improvements, closure

**Tasks.**

1. Remove `gazflow-legacy`, `compressor_diag`, `generate_gaslib11_reference`, internal reference GasLib-11, the 87 environment variables, `presets.rs` by number of nodes (absent from the tree as of December 24, 2026), associated benchmark scripts.
2. Measure all performance targets in §5.3 of the plan on **complete** networks and record them in `07-numerics.md` along with the measurement machine. Profile cases that miss their targets (`perf`, `flamegraph`) and document the remaining options (Rosenbrock methods, specialized solver).
3. Documentation closure:
   - `docs/archive/v1/`: old `equations.md`, `validation.md`, plans, diagnostics 582, with a banner.
   - `limitations.md` rewritten for only the v2 kernel.
   - `docs/science/README.md`: index updated; validation matrix regenerated, without unexplained red cases.
   - `audit-2026-12.md`: each finding carries "corrected by Lx (test …)" or "obsolete".
   - `README.md`: "What GazFlow does", "What GazFlow does not do", comparative table with an updated SIMONE simulator (audit §7), without overstatement.
   - Cross-reading: each equation in `docs/science/model/` is found in the code at the indicated path, with the same notation.

**Acceptance.** `grep -r GAZFLOW_ back/crates/gazflow-core` empty; no test `#[ignore]` without dated reason; complete validation matrix; version 1.0.0-rc.

---

## 2. Correspondence between findings → work packages

| Findings | Lot |
|---|---|
| A-C3 (provisional), A-C9 (documentation), A-M24 (assertion), document discrepancies | L0 |
| A-C8, A-M8, A-M9, A-M10 | L2 |
| A-M2, A-M7, A-M11, A-M12 (data), A-M16, A-H2 | L3 |
| A-C2, A-M1, A-M5, A-M6, A-M26, A-C3 (definitive), A-M31 | L1, L4 |
| A-C1, A-M3, A-M4, A-M13, A-M14, A-M15, A-M17, A-M18, A-H1 | L5 |
| A-C4, A-C5, A-C6, A-C7, A-M19 to A-M25, A-H3 | L6 |
| A-C10, A-M12 (verdict), A-M27, A-M28, A-M29 | L9 |
| A-M30 | L10 |

## 3. Tracking

Links identify the revisions of each work package integrated into the candidate version. Candidate version measurements are listed in [Chapter 07](../science/model/07-numerics.md#budget-d14-on-complete-networks).

| Lot | Status | Revision of work package | Date | Remarks |
|---|---|---|---|---|
| L0 | Validated in CI | [18dab6a](https://github.com/Improba/gazflow/commit/18dab6a01e84bd36619be52df5066b7b0e87c668) | 2026-12-04 | Convergence indicators and TRR154 reproduced prior to correction. [CI green on 18dab6a](https://github.com/Improba/gazflow/actions/runs/47318024133) |
| L1 | Validated in CI | [cb692f2](https://github.com/Improba/gazflow/commit/cb692f29769b01bdc22e821039869bdf631a9b93) | 2026-12-04 | Workspace, kernel contracts, local AD, and LU sparse |
| LV | Infrastructure validated in CI, continuous work package | [715eace](https://github.com/Improba/gazflow/commit/715eace14ea76d104eab3c57c4906a20396b6551) | 2026-12-04 | Seven analytical cases, HEOS, pandapipes, GasModels, and morgen oracles reproduced. TRR154 and Osiadacz coverage detailed in the [transient references](../science/validation/transient/README.md) |
| L2 | Oracles verified, thermal budget partially achieved | [3e7e0c6](https://github.com/Improba/gazflow/commit/3e7e0c6f98476fcea70a85fe098a488b6e0876ce) | 2026-12-04 | GERG, ISO, and viscosity references verified. Target D14 for Z and its derivatives achieved in pressure only, cubic and on the three local isothermal configurations measured. In multisource thermal, local splines are calibrated and accelerate measured calls. D14 remains unconfirmed in binary and off-target in ternary |
| L3 | Validated in CI | [0c54f89](https://github.com/Improba/gazflow/commit/0c54f8937e10b46e53d9bdd47c501d35f5f67c4b) | 2026-12-04 | Typed network, strict readers, six GasLib versions pinned and bridge `validation-case/v1` |
| L4 | Validated in CI | [4acdaa4](https://github.com/Improba/gazflow/commit/4acdaa438f90e9e986b19411b6b443338630c5f8) | 2026-12-04 | Ten analytical cases, four comparison networks from Pandapipes, one thousand synthetic networks for robustness and [mutation report](../science/validation/mutations/l4-pipe.md). On [GasLib-4197 passive](../science/validation/benchmarks/gaslib4197-passive/README.md), four cold iterations and two hot iterations. On eight cores, 76.1 / 42.0 ms in GERG direct and 46.9 / 37.0 ms in table. The initial scenario remains tested for pressure incompatibility. |
| L5a | Validated in CI | [57fc9fe](https://github.com/Improba/gazflow/commit/57fc9fe82d68ded9fd9b112fd153f3b99dd5a584) | 2026-12-05 | 21 network tests, including departures from incorrect operating modes, floating zones, and undetermined shared regions. |
| L5b | Validated in CI | [99df2d1](https://github.com/Improba/gazflow/commit/99df2d15528a76918822e2f8b12164d85b5391b2) | 2026-12-05 | GasLib-11 point, aspiration model and exact variant via inversion of GERG entropy and enthalpy |
| L5c | Validated in CI | [122520b](https://github.com/Improba/gazflow/commit/122520b10e2f4ec9a5b316ca61f4f70e4513a21b) | 2026-12-05 | [Compression studies 11 and 24](../science/validation/stations/service.md), [GasModels 40 vs 135 comparison](../science/validation/stations/README.md). [Counter-test GasLib-582](../science/validation/diagnostics/compressor-bypass-582/README.md) |
| L6 | CI green, open qualification | [bfc1b37](https://github.com/Improba/gazflow/commit/bfc1b37c3c900c67d6dc9c650c0e32515eab9be8) | 2026-12-05 | On GasLib-135 complete network, 2 factorizations for 288 time steps rejected. Simulated runtime of 24 h remains outside target. [Measurements on complete networks](../science/model/07-numerics.md#budget-d14-on-complete-networks). [Scope of Cha09, TRR154 and Osiadacz](../science/validation/transient/README.md). |
| L7a | Validated in CI | [7450b68](https://github.com/Improba/gazflow/commit/7450b6881e9c5f7fa10c71a38fdea7724d747854) | 2026-12-05 | [Enthalpy-hydraulic coupling](../science/model/05-thermal.md), expansion against CoolProp, reversal of direction and station balance |
| L7b | Validated in CI | [8434ddc](https://github.com/Improba/gazflow/commit/8434ddcb1d30e17b42f3e4c60aefe0bce8bdb8f0) | 2026-12-05 | Thermal transient validated in CI with tests, mutations, and Docker construction |
| L8a | Validated in CI | [6195411](https://github.com/Improba/gazflow/commit/6195411ed39e94b2ca44c68c3e7c085a8d531a27) | 2026-12-05 | [Mixing, counting references, and energy nomenclature](../science/model/06-quality-energy.md) |
| L8b | Validated in CI | [1a5463b](https://github.com/Improba/gazflow/commit/1a5463b25e32b605fbda620a523c9ed29d0881d7) | 2026-12-05 | Mass coordinate slices, molar balance, shifted EOS, restart and acceptance test schedule. Eleven quality tests and fifteen successful hydraulic regressions in Docker. |
| L9 | Validated in CI | [ba934b5](https://github.com/Improba/gazflow/commit/ba934b58eabae47231e369fef0a68c94609499c8) | 2026-12-05 | NLP IPOPT, replay, outlet capacity and locally controlled unavailability. [Complete nominations and independent comparison](../science/validation/nominations/) on 11, 40, 135 and 582 nodes. |
| L10 | Validated in CI | [9badc9d](https://github.com/Improba/gazflow/commit/9badc9dfc8f5ff8fc5fae77679a39f3acb9383ac) | 2026-12-05 | [Twin experiment, rank and efficiency](../science/model/09-calibration.md#validation) |
| L11 | Switch and contracts validated; performance monitored in L12 | [103ccde](https://github.com/Improba/gazflow/commit/103ccde0cc0b05c689e34db92bbba8c4cf47d232) | 2026-12-05 | Routes and archives v2 validated with and without IPOPT. Day and peak periods replayed in Chrome, both without a verified point. Transient thermal behavior and quality verified via WebSocket; Workproba contract validated over HTTP. The binary retains the sensor `/api/health`. Docker tests, validation, and mutations pass in CI. On the differential benchmark L11, binary and ternary composition cache readings have exceeded the 20% threshold. |
| L12 | Candidate version selected with reserves L2, L6 and D14 | [8512eb9](https://github.com/Improba/gazflow/commit/8512eb91b180aa1d8eaf5514557c12519aaa3313) | 2026-12-05 | Historical solver removed, three crates at 1.0.0-rc. Twenty-four cases validated and a fully quantified inter-model comparison. [Matrix](../science/validation/README.md), [benchmarks on complete networks](../science/validation/benchmarks/d14-full-networks/README.md). |

**L11 Supplement of December 15, 2026.** The [on-demand transient outputs](../architecture/api-v2.md#transient-calculations-over-http-and-websocket) from work package 2A are available via HTTP, WebSocket, archive, and the interface. The full mode remains the default.

## 4. Compliance review of December 5, 2026

Core re-read against this plan after closure of L12. No formula, sign, or unit errors identified. Integrated corrections:

| Lot | Correction | Verification |
|---|---|---|
| L4 | Newton no longer declares convergence without computing a search direction. Fixed loss regularized, zero at zero flow and independent of arc orientation. Speed and Mach warnings evaluated at the low-pressure end. A warning is triggered when a published pressure exits the EOS table range. | `parallel_laminar_split_follows_the_fourth_power_of_the_diameter`, `fixed_loss_antenna_without_demand_is_orientation_invariant`, `mach_warning_uses_the_low_pressure_end_of_the_cell`, `pressures_outside_the_eos_table_range_are_named_in_the_warnings` |
| L5c | Station control written in complement to delivered flow: inverse flow excluded, closure by law when no port limit vanishes at positive flow, drive stopped at zero power. | Shutdown tests of `steady_l5c` and truth table of `station_law` |
| L6, L7b | Thermal slices fusion according to the temperature tolerance of the time step, mass, mole, and enthalpy conserved. TR-BDF2 overshoot detected behind a stiff front measured. | `weak_ground_exchange_keeps_the_parcel_count_bounded`, `tr_bdf2_closure_front_overshoot_is_measured_and_bounded` |
| L9 | Decreasing relaxation levels, judged against their own level. Maximum differential of closed valves constrained in the NLP. Separate setpoints for parallel regulators. Alternatives involving unavailable facilities rejected. N-1 islanding qualified with fixed controls. | `nova_nlp`, `nova_verify`, `api_v2` tests with IPOPT |
| L11, L12 | Modules from the 0.2.x engine removed from `gazflow-io`. Steady-state fingerprint extended to gas, temperature, and mesh. Archive reading outside the executor. NoVa rollback stamp aligned with configured table. | `gazflow-io` and `api_v2` tests |

### Open discrepancies as of December 6, 2026

These discrepancies in the plan remain open after the improvement campaign (section 5). They are described in [limits](../science/limitations.md) and model sheets.

- §5.1, line and column balancing: pipe lines are referenced to a global reference pressure.
- §5.2, order recovery after a discontinuity: a single Euler step precedes TR-BDF2 restart, whose monotonicity floor does not guarantee overshoot avoidance. The B3 work package, intended to address this point, has not started.
- L6 task 2, mesh rule: API v2 derives a default cell length (`Δx = 2·c·f·Δt`, up to 1,000 cells per pipe), but the core retains one cell per pipe without provided value. Beyond the cell limit, the study may still fail with "cannot fit a step".
- L6 and D14, transient budget: a GasLib-135 simulation of 24 hours at a maximum time step of 300 s takes approximately 11.5 s for a target of 2 s. The embedded estimator remains an option, and doubling the time step remains the deficiency (B1 work package not completed).
- L9, envelope tolerances during replay: the NLP targets at most the solver's relative tolerance, which is applied by replay; it remains absent from declared tolerances (`Tolerance`).
- L9, published nominations: GasLib-582 (`mild_618`) and GasLib-135 remain `not_found`. For 582, the 76 published combinations are assessed with a named rationale. The proposed mixed-stage (MILP) approach for discrete decision selection remains an unimplemented architectural decision; the current ranking orders the trials without convex relaxation (partial lot A6).
- L5c, mixed configuration of station 5 in GasLib-582 (`config_3`, one piston and one turbo-compressor on two shafts within the same stage): the distribution between the two shafts retains a degree of freedom. The direct calculation requires an imposed speed on one of the shafts, and NoVa does not yet compute this.
- L5a, closed regulator supplying a node without storage: corrected in December 2026. The closed zone without storage maintains its initial time-step pressure (limited to zero volume), and a zone with a draw-off passes through pseudo-transient continuation. Test `closed_regulator_feeding_a_zone_without_storage_holds_its_pressure_then_reopens` replaces the previous singularity assertion. The defect of fixed terminal losses (slope `ξ/ε`) is fixed by SIMONE parity plan work package 1B: the loss is constant on the operational branch.
- L6/L7, storage with thermal relaxation (default law since 24 December 2026). The path without EOS evaluation reads temperature rows from the table at intervals of 1 K up to 6 K, with an error below 5·10⁻⁹ of ρ ([technical note](../science/model/02-pipe.md#thermal-relaxation-storage)). With `thermal` (25 December 2026), the hydraulic stage follows the same relaxation using the study's thermal model for heat transfer (`τ = ρ c_p D/(4U)` to the soil or a radial film to the wall), starting from parcels transported without work or heat transfer. The isothermal fallback and stamp normalization have been removed. Explicit `isothermal` retains the previous behavior. The error against exact adiabatic filling is 25 Pa at 15 s (previously 125 Pa). For constant-volume cooling it is 9.3·10⁻⁵ K (7.3·10⁻⁴ K), with second-order convergence. The density difference at the start of the next step is 6·10⁻⁶ at 3 s versus 1.6·10⁻³ for isothermal storage ([thermal coupling](../science/model/02-pipe.md#coupled-thermal-analysis)). The studies recalculated with relaxation on 25 December 2026 were C03, C04, couplage56 (thermal coupling), B02, B03, B04, matin55 and estime56 (closing inventory assessed at the reference temperature and by its impact relative to the decision margin, confirming the choice). The other transient and planning reports carry a dated note identifying calculations with isothermal storage. The review on 25 December 2026 found that an earlier study package with no storage law specified was replayed using relaxation. It now replays with isothermal storage, and the package always identifies its law.
- L6, GasLib-582 over 24 hours at imposed step (`gaslib582_day_imposed_step_integrates_without_stopping`): cumulative balance defect of 1.51·10⁻⁷ kg with default relaxation (3.0·10⁻⁸ kg in isothermal condition, 2.16·10⁻⁷ kg with exact form, 6.9·10⁻⁹ kg in adiabatic condition), each step below 5.5 ε of a 4.7·10⁷ kg storage inventory. The absolute threshold of 10⁻⁷ kg (10 ε of inventory) was tighter than the random rounding step over 288 steps; the test is now bounded by the relative ceiling of `transient_mass_carry` (4·10⁻¹⁴ of inventory, 1.9·10⁻⁶ kg here), decision of December 25, 2026.
- Closure of stations on pressure inversion (lot A9): detection of a repeating mode sequence lacks a test.
- C1, GasLib-4197: the network publishes no composition. Sources are transported as pseudo-components (global quantities) and the full `hot_2476` network converges under declared study assumptions (control commands "all open", reference pressure at the upper boundary published, injected gas outside sources taken from the nearest source: `QualityInput::injection_gas`, `gazflow_io::v2::gaslib::study`, test `steady_gaslib4197_global`); 698 pressures out of 4,197 exceed their published bounds. Remaining commands and injection gas are qualified, and the density database is retained if compositions are provided.

### History of differences and dated recordings

The recordings below are preserved as they were written. They describe previous or intermediate states of the campaign of December 6; the current state is listed above and in section 5.

Closed differences during the campaign:

- L9, peak demo GasLib-11: the `assembly/system/nlp.rs` index overrun is corrected (the power margin of a stopped drive at the starting point remains present in the station block; a typed error replaces any overrun). The peak demo retains its verified point (`feasible`) with `entry01` as with `entry02`. The daily demo remains `feasible` with the two anchors (two stations in forced bypass).
- L11, front demos (December 15, 2026). The study page reads stations in `network.edges` and proposes the published command and forced bypass for each (four configurations). The HTTP test with IPOPT verifies both GasLib-11 demos with G20, the two stations in forced bypass during the day and in service at peak. Default gas H remains verified during the day. The replay without complete coordinates opens on the schematic. [Demonstration Path](../quickstart.md#4-validate-a-nomination)

#### Recordings prior to the December 6 improvement campaign

Continuation of December 6, 2026 (NoVa on GasLib-582 and 135). Journal `attempts`: Case 582 with the first topology fails to assemble the NLP within 2 s (`valve_1` opened short-circuits `compressorStation_1`: "active station ports take the same pressure in a contracted group"). The reconfigured topology (`valve_1`, `valve_9`, `valve_10`, `valve_20`, `valve_25` closed) reaches IPOPT: at 160 iterations, status -1 (maximum iterations reached, sum 118); at 2,000 iterations, status 0 converging to a locally infeasible point (sum 2.41, 2.14 with station 5 in bypass, 2.13 with station stopped). Dominant violations: minimum nominated pressure of `sink_122` (0.33), maximum flow rates from sources, `innode_3`, `controlValve_9`. Case 135: one configuration, status 0, sum 0.103 on nominated flow bounds, consistent with GasModels. No point reaches replay, thus neither parallel stations nor enumeration order (first mixture before "all in bypass": the odometer first varies the last station) are responsible for these two cases. Corrections made: replay commands for flow splitting in parallel stations (without them, replay rejects the point, `replay_flow_error` on each station) and status `ill_posed` naming these stations at steady-state factorization failure. Not implemented: zone without pressure reference diagnosis (depends on iteration). Final status: 582 and 135 `not_found`.

Transient GasLib-135, continuation of December 6, 2026 (shared post, 8 threads, 1,728 stages): full post-processing limited to the last stage of the published state reduces 12.6 to 13.3 s to 11.2 to 11.7 s, results identical to the bit (`transient_reference` unchanged). The embedded error estimator of TR-BDF2, added as an option (`step_control.error_estimator`, default `step_doubling`), gives 3.5 s (580 stages, zero rejection, maximum error 0.7% of tolerance); it remains an option due to lack of robustness at the Courant floor on network `transient_reference` (see [07-numerics](../science/model/07-numerics.md)). Budget D14 (< 2 s) is still exceeded at the maximum step of 300 s of the benchmark, maintained at 1.77 s (doubled step) with a maximum step of 1,800 s.

GasLib-135 transient run on December 6, 2026 (calm post, 8 threads): 20.8 s before, 11.3 to 11.8 s after reusing the system structure between stages and ordered parallel evaluation, results identical bit by bit; the previous value of about 80 s came from a loaded post; post-processing is then limited to the published state (gain of approximately 10%, measured on shared post); the Newton cost remains. With embedded estimator option: 580 stages instead of 1,728, 3.5 s. Budget of 2 s not met in default mode at maximum step of 300 s.

Follow-up on 6 December 2026 (`.cdf` decisions and fuel in NoVa). The `nominated_study` example reads the `.cdf` file for GasLib-582 and turns it into groups of alternatives (76 combinations, `attempts` log with `choices`). The `FuelAllowance::AnchorCoversFuel` option bounds the anchor by `nomination ≤ débit ≤ nomination + combustible` in the NLP and replay (default `fixed`, GasLib-11 day and peak unchanged, option unavailable through the server API, which includes `choices` only in its contract). For 582 `mild_618`, the result is `not_found` with a best sum of 1.348 (previously 2.41) and 4 of 76 decisions that can be assembled. For 135, the result is `not_found`, 0.0794 (previously 0.1034). Outstanding items include active mode for GasLib fixed-loss regulators (21 regulators forced into bypass), the first discrete stage and a mixed station configuration for 135. [Study](../science/validation/diagnostics/gaslib582-nomination-feasibility/README.md)

## 5. Improvement campaign on December 6, 2026

The work follows the [improvement plan](plan-ameliorations-2026-12.md). The table below describes the deposit state after the campaign.

| Lots | Technical status |
|---|---|
| A1, A2 | Active GasLib regulators accept their published terminal losses. NoVa handles isolated components based on their balance and documents replay references. At identical budget on `mild_618`, the number of calculated phase 1s increases from 4 to 16 after A1, then to 52 after A2. |
| A3, A4 | The split between network nodes follows their weights and the nodes actually under regulation. The alternatives respect the operating modes of `.cdf` and the configurations of `.cs`. The internal mixed configuration of station 5 in GasLib-582 retains a degree of freedom between two different trees. [Station Model](../science/model/04-station-control.md) The correction is estimated to take two or three days: a dedicated preparation for the NLP would preserve the degree of freedom, the balances, and the constraints of each compressor, declare in `fixed_machine_speed_per_s` the calculated speed on one of the two trees, and the direct solver would replay this command with the station setpoint while independently controlling the distribution and the two envelopes. Tests would cover a synthetic station with dissimilar machines and the published configuration. |
| A5, A6 | The balance filter and pressure score organize the tests. On GasLib-11, the daily and peak demos are verified at the first nonlinear trial with both anchors. On `mild_618`, the 76 published combinations are examined. The filters exclude 70, five pass in phase 1 and one remains blocked at assembly. The filter is only a necessary condition; its cut on `d3`/`d1_4` has been verified by duality (deficit of 8.555 kg/s). The score orders the tests without being a convex relaxation: A6 is only partially realized. [Bench NoVa](../science/validation/nominations/README.md) |
| A7, A8, A9 | The API and the front publish the fuel and the log. The steady-state component identifies the demand zone that loses its reference and handles pressure inversion at stations under suction setpoint, flow rate, or speed control. Detection of a repeated sequence of operating modes lacks a test. |
| B1, B3 | Rounding correction at the time step interface has been integrated. A prototype stiffness filter was tested and then withdrawn: it is not in the repository, and its figures (11 rejections versus 4 in the tight scenario) are not reproducible from the repository. Lot B1 remains open and B3 has not started. Duplication remains the defect, and progressive restart after discontinuity is deferred. |
| B2 | Reuse of residual between Newton and its linear solver. On GasLib-135 (D14, 24 h, maximum time step of 300 s, 8 Rayon threads), the median of three iterations is 11.492 s compared to 12.217 s before residual reuse, with 1,728 stages and the same bit-by-bit trajectory. A previous integrated series yielded 11.744 s; the two series are not overlapping, and the reference value is that from the measurement sheet. The 2 s target remains open. [Measurements](../science/model/07-numerics.md) |
| C1 | Incomplete lot. Volumetric nominations are usable with source compositions and imposed pressures from the study. GasLib-4197 is computable end-to-end under declared study assumptions (see C1 of discrepancies) but outside the published pressure bounds at 698 nodes; with provided compositions, the source retains `normDensity` GasLib while outputs adopt EOS density, two bases that may diverge. Commands, pressures, and volumetric envelopes remain to be qualified. |
| C2 | The convective steady-state option aligns the transient API initialization with the same flow law. [Flow law](../science/model/02-pipe.md) |

On GasLib-582, `mild_618`, `mild_2` and `cold_5` remain at `not_found`. The `cold_5` journal covers all published decisions without assembly blocking. The reference scenario `mild_618` maintains a block with the published decisions and 12 in the extended search, which has reached its budget. The first mixed stage proposed in the plan remains an architectural decision. [Nominations Results](../science/validation/nominations/README.md#replay-of-december-6-2026)
