# What can we establish with public data?

**Thermal modeling, 22 December.** C03 corrects the [bias from successive contacts](../science/validation/transient/paroi53/README.md).
E06 adds [finite-rate heat transfer in a vessel](../science/validation/transient/e06/cuve/echange53/README.md).
In the [twenty-branch study](../science/validation/transient/e06/branches53/README.md),
all 24 predicted crossings occurred too late, ruling out the heat transfer law tested in this configuration.
Network rupture remains outside the validated scope.

**Decision as of 22 December 2026.** We reviewed [all 23 use cases](plan-implementation-simone.md#register-of-23-use-cases)
and identified **22 reproducible workflows across 23 use cases**.
Six of the 54 work packages remain partially complete. None of the four families
has passed its acceptance tests for replacing SIMONE. The [gap analysis](ecarts-simone.md)
lists the capabilities the vendor describes publicly and the exit criteria.

[Initial tests](six-chantiers.md) · [Further experiments and decisions](essais-reprise.md)

## Plan after the second review

1. **Start with the decisions engineers need to make.** Can they resume a study,
   identify a limit, secure the next day’s supply, choose a cheaper setpoint or
   recognize an uncertain alarm? For each question, include a case in which
   the engineer should reject the proposed decision.
2. **Test sensitive assumptions before long campaigns.** When the mass of gas appears
   to have returned to its initial value, replay a full week without a reset.
   Compare costs at equal service for each customer, restoring linepack.
   Check reachability before running the large network. Evaluate each loss
   and each negative test window separately.
3. **Define how to distinguish the alternatives.** A list of options or a good
   average can hide a failure. Retain failures and the original thresholds.
   Distinguish physical evidence, analytical references, comparisons between
   two time steps and software acceptance tests.
4. **Time the entire command.** The practical targets are 5 to 10 s or less
   for a day on the 135-node network and under 5 min per large-network
   simulation with prepared inputs. Time the search for settings, replay and
   file reading separately. Run at most two heavy jobs under a combined quota
   of four CPUs, without exclusive CPU affinity. Results from a shared machine
   cannot establish a speed ratio relative to SIMONE.

## Results and next decisions

The first column indicates whether a reference case can reproduce a decision.
It may be a benchmark or a rejection on physical grounds. For R21, reproducing
the software rejection does not establish the physics of rupture.
The second column distinguishes completed tests from known limitations.
The third gives the next useful check. The linked reports distinguish standalone
experiments outside the engine, analyses of public data and measurements on the
product. Software development, synthetic reference cases and handover between
engineers can all proceed without private data.

### F1 · Study a network

| Use case | Verification and decision | Next check |
|---|---|---|
| R01 Import · reference case | [GasLib-39](../science/validation/nominations/gaslib39/README.md) covers 60 scenario and asset pairs. Nodal minima take precedence at the six ambiguous inlets. The [six pressure decisions](../architecture/import-tables.md#transferring-reviewed-minimum-pressures) remain readable after exporting and reimporting the tables with their accompanying file. | Have a reviewer check the revision, units and coordinates after export and reimport. Only a correction from the provider can confirm its intent. |
| R02 Resuming a study · reference case | The [clean server test](../testing/passation40/rejeu.md) covers three self-contained study packages, one inconsistent package and an interrupted run. | Give only the participant package to an engineer who did not prepare the cases. |
| R03 Maneuver · reference case | With a [finite-travel valve and friction](../science/validation/transient/regulation42/README.md), both sustained peaks are rejected on three grids. The two reduced demand profiles deliver 68 and 66 kg in sixteen seconds. | Test a nonlinear actuator and measurement delays against an instrumented reference. |
| R04 Compression · reference case | At [station 5 on GasLib-582](../science/validation/planning/actif40/README.md), raising the setpoint each day saves 150.967 kg of fuel. Delivered flows remain identical at every step over 48 h. | Compare several active stations with compressor map limits and changes in gas quality. |
| R05 Supply duration · reference case | After [reducing withdrawal](../science/validation/transient/regulation47/README.md), the two synthetic reference cases deliver 68 and 66 kg in 16 s. Sustaining the peak is still rejected. | Of [28 scenarios with delays](../science/validation/transient/regulation49/README.md), 22 sustain delivery for 24 s. Check the delays using measured actuator data and valve curves. |
| R06 Reporting · reference case | For the [deviation at peak demand](../testing/passation40/rejeu.md), the value, node, time and coverage were checked in Chromium and in the report. | Ask an engineer to explain the decision without assistance using only the reopened study package. |

### F2 · Plan and size the network

| Use case | Verification and decision | Next check |
|---|---|---|
| R07 Mixtures · reference case | For [CH₄ and H₂](../science/validation/h2-binary-thermophysics/README.md), 62 of 391 density values fall outside the published uncertainty. | Hold out entire compositions to distinguish thermodynamic bias from transport and measurement effects. |
| R08 Scale · reference case | On the [modified 4 197-node network](../science/validation/transient/c05/pilotage42/README.md), controlling sources 10 and 11 reduces violations of the study pressure limits from 212 of 302 step ends to zero of 325. Final linepack differs by +2.10 kg. With compensated summation of linepack, the reconstructed balance exceeds 10⁻⁷ kg at zero step ends, down from 77. [Column traversal](../science/validation/transient/c05/colonnes45/README.md#pilot-day) takes 186.34 and 153.08 s instead of 252.09 and 267.78 s, with identical outputs apart from machine measurements. Across four [commands with a prepared initial guess](../science/validation/transient/c05/stabilite46/README.md), median times are 144.51 s with two threads and 140.95 s with four, with identical results. The 38 original ceilings and one original flow limit remain incompatible. [Applying the settings to three nominations](../science/validation/transient/c05/nomination50/README.md) reveals pressure or flow limits in every case. | Verify actual availability, original limits and robustness under another nomination. Check the margin between observations. |
| R09 Cost · reference case | The study covers [three 48 h plans](../science/validation/planning/actif40/README.md) on GasLib-582. At a fixed price, the daily increase saves €75.48 compared with holding the setpoint constant. With a surcharge on both mornings, holding the setpoint saves €5.62. | Test the ranking on held-out public prices and trajectories with multiple compressors. |
| R10 Capacity · reference case | In a [looped distribution network](../science/validation/distribution/e05/cascade/README.md), the diameter changes the delivery verdict at the same flow rate. | Add a machine failure and peak profiles. Quantify lost service per customer. |
| R11 D and D+1 · reference case | [GasLib-582 resumes at midnight](../science/validation/planning/replan42/README.md). Three noisy pressure readings at a regulator allow reconstruction of the 72 steps from an exact 21:00 checkpoint. Retaining the 21:00 linepack introduces a 770 kg error. The [replay on two time grids](../science/validation/planning/replan50/README.md) retains the original decision before comparison. After a peak shift, the simulated outcome confirms the [06:00 decision](../science/validation/planning/matin55/README.md) with both isothermal storage and thermal relaxation. | [Restarting with delayed measurements and unknown demand](../science/validation/planning/replan49/README.md) improves linepack estimates in two cases on the same grid. Change the reference mesh and parameters. |

### F3 · Use observations

| Use case | Verification and decision | Next check |
|---|---|---|
| R12 Estimation · reference case | From January to March 2023, [recalibration](../testing/prevoir47.md) reduces error during outages in 13 of 14 cases relative to Prévoir 46, with 11 of 28 cases passing overall. From October to December, [triggering on observed delay](../testing/prevoir47b.md) reduces this error in 1 of 14 cases, with 4 of 28 cases passing. | Keep the tests separate by holdout set. Check peaks using enough timestamped measurements and actual receipt times. |
| R13 Replanning · reference case | Two [physics-based plans for the next day](../science/validation/planning/replan42/README.md) start from the same reconstructed state and retain day 1. The choice depends on the tariff announced at midnight. The [150 s replay](../science/validation/planning/replan50/README.md) confirms the choices for the original profile. With the peak shifted, the ranking passes the checks after [carrying the mass residual forward](../science/validation/planning/report55/README.md). | [Late measurements](../science/validation/planning/replan49/README.md) leave a demand error. Expand the choice of controls and test an independent demand profile. |
| R14 Alarms · reference case | The [35 replays](../testing/surveillance47/README.md) locate 58 of 70 losses through alarms and flag a secondary discrepancy for each of the other 12. A common bias also produces two false discrepancies. | Verify source independence, shift fault times and measure receipt times using separate clocks. |
| R15 Continuity · reference case | With the [SQLite log and local reader](../testing/surveillance42/README.md), a stop between receipt and acknowledgment leaves 30 unique receipts in order with the original timestamp preserved. A [live backup](../testing/reprise49/README.md) preserves 12 receipts after storage loss. [Recovery after transfer](../testing/reprise50/README.md) restores 30 receipts after loss of primary storage on the same host. [Four export interruptions](../testing/reprise50/interruption.md) verify the role of the final marker. | Test loss of the site during transfer and failover between sites. |

### F4 · Extensions

| Use case | Verification and decision | Next check |
|---|---|---|
| R16 Training · reference case | The [isolated session](../testing/formation-e01.md) includes a clock and debriefing. | Involve two people, allow unrestricted decisions and pauses, and assess resumption independently. |
| R17 Pig tracking · reference case | For [two passages at Delft](../science/validation/racleur-e02/README.md), the predicted arrival is 1.48 s late when speed is calculated from upstream density. | Test a variable-speed model on another route with documented friction. |
| R18 H₂ and CO₂ · reference case | For [pure-fluid properties](../science/validation/special-gas/e03/README.md), 14 of 151 H₂ densities fall outside the uncertainty range. | Hold out states near the limits. Explicitly test phase-based rejections and equipment. |
| R19 Energy · reference case | In the [Foothills report](../science/validation/comptage-e04/foothills/README.md), 16 days agree within rounding, with 15 discrepancies after a time shift. | Establish separate traceability for higher heating value, volumes and energy before qualifying the metering system. |
| R20 Distribution · reference case | [Six cascade studies](../science/validation/distribution/e05/cascade/README.md) verify reversal and saturation against the independent solution. | Extend steady-state testing to closure and restart with documented pressure regulator dynamics. |
| R21 Accident · open | The [training worksheet](../science/validation/transient/e06/README.md#scientific-scope) checks the route and orifice. [Vessel pressure crossing times](../science/validation/transient/e06/cuve/etude/README.md) are available in the browser and CLI. [Returning waves in air](../science/validation/transient/e06/retours47/README.md) reveal discrepancies after reflection. The [isolated tube](../science/validation/transient/e06/tube49/README.md) allows a comparison of ideal expansion and a [benchmark with wall heat transfer](../science/validation/transient/e06/tube49/paroi/README.md) across 16 sensors. Predictions still disagree with [delays measured on twenty branches](../science/validation/transient/e06/branches50/README.md) in 11 of 24 adiabatic cases, then in [12 of 24 cases](../science/validation/transient/e06/branches51/README.md) with a smaller effective area. | Continue rejecting pipe rupture simulations. Obtain opening conditions and synchronized pressure and temperature series for branches undergoing rapid depressurization. |
| R22 Installation · reference case | Tested [Linux in a container](../testing/deploiement-e07.md) and a [fresh protected API](../testing/passation40/rejeu.md). | Repeat installation, upgrade and rollback on each selected target. |
| R23 Hydrates · reference case | [Dissociation tests](../science/validation/hydrates-e08/validation40/README.md) show agreement at 22 points in the model’s domain. The [two new dew point measurements](../science/validation/hydrates-e08/rosee42/README.md) give deviations of −3.08 and −4.03 K. A [comparison across 48 CH₄ and CO₂ equilibria](../science/validation/hydrates-e08/melanges50/README.md) supports continued rejection of mixtures. | Keep using the supplied dew point and rejecting mixtures. Test a multicomponent equilibrium closure before extending the model. |

## Next steps with open data, in priority order

1. **R11 to R13.** Vary the reference parameters and mesh with unknown demand and late measurements. Include persistence and previous-day forecasts in every comparison.
2. **R14 and R15.** Test cross-site recovery with an independent source for events after the backup. Test whether measurements are genuinely diverse.
3. **R03, R05 and R08.** Bracket the time at which pressure crosses its limit. Keep the original and study constraints separate. Check the large-scale scenario with another nomination.
4. **R21 and R23.** Isolate property and measurement errors before changing correlations. Require an experiment on branched pipes after wave reflection before drawing conclusions about rupture.

## What requires a third party?

The F1 handover and the F4 training exercise can use the public corpus.
Their value depends on independent human decisions. Qualification for a
specific operator requires timestamped operating datasets, site-specific
equipment characteristics and details of the measurement chain.
A direct runtime comparison with SIMONE requires identical networks,
controls, tolerances, outputs and resources for both engines.
The figures above assume no access to these inputs.
