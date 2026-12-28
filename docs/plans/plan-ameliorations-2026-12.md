# Improvement plan for GazFlow, December 2026

> **Status as of December 6, 2026.** This plan was executed on December 6, 2026. The lot-by-lot result is listed in the [Section 5 of the lot tracking](plan-noyau-v2-lots.md#5-improvement-campaign-on-december-6-2026). Remaining open issues:
>
> - B1, robust on-board estimator: a stiffness filter prototype was tested and then withdrawn; doubling the step remains the defect; B3 has not started.
> - Target of 2 s over 24 h for GasLib-135 at maximum step of 300 s: not met (approximately 11.5 s after B2).
> - C1: GasLib-4197 is still not computable end-to-end, due to lack of published composition.
> - First mixed stage (MILP): architectural decision not taken.
> - GasLib-582 (`mild_618`) and GasLib-135 remain `not_found`.
>
> The body of the plan below is preserved in its pre-execution state.

This document serves as an execution rail for a developer. It starts from the repository state at commit `5cb79a9` (branch `main`, version `1.0.0-rc`) and describes, lot by lot, the objective, the approach, the files involved, and the tests that prove the lot is complete.

The plan was not executed in a blank state. The paths and symbols cited have been recorded in the code; the approaches are recommendations, not certainties. When an approach is marked "to verify first", the developer reads the code before committing and deviates from the plan if the code contradicts it, documenting this in their report.

## 1. Objective and priorities

GazFlow aims to be an alternative to SIMONE. Three shortcomings currently prevent handling large public networks:

1. **Nomination on large networks.** On GasLib-582 (`mild_618`) and GasLib-135, NoVa performs `not_found`. On 582, only 4 out of 76 published decision combinations are feasible. The cause is known: active regulators with fixed pressure losses are not combinable, isolated components are rejected, and no prior filtering of discrete decisions is applied.
2. **Transient speed.** On GasLib-135, 24 hours take 11.2 s to reach a 2 s objective. An embedded error estimator gives 3.5 s but remains optional due to lack of robustness.
3. **GasLib-4197.** The dataset is not usable: no normal density at outputs, 113 fixed pressure losses for regulators without reference flow.

Work packages are grouped by construction phase. The recommended order is listed in section 8. Phase A is the one that advances the product the most.

| Lot | Title | Size | Depends on |
|---|---|---|---|
| A1 | Active regulator with fixed pressure loss | several days | — |
| A2 | Isolated component in NoVa | 2 to 3 days | — |
| A3 | Load sharing among parallel stations | 2 to 3 days | — |
| A4 | Regulator modes and station configurations as alternatives | 2 days | A1, A3 |
| A5 | Balance filter before the NLP | 3 to 4 days | A2 |
| A6 | Exploration order by relaxation | 1 to 2 weeks | A5 |
| A7 | Server and front-end exposure | 2 days | A4 |
| A8 | Diagnosis of pressure-unreferenced zones | 1 to 2 days | — |
| A9 | Closure of a station whose setpoint requires p₂ < p₁ | 3 days | — |
| B1 | Robust embedded estimator, then default | 3 to 5 days | — |
| B2 | Newton cost per stage | 3 to 5 days | — |
| B3 | Order recovery after a discontinuity | 2 days | B1 |
| C1 | GasLib-4197: outlet flows in normal volume | 3 to 5 days | A1 |
| C2 | Optional kinetic term in steady state | 2 days | — |

## 2. Common rules for all lots

Read `AGENTS.md` at the root before starting. The rules below complete it.

### 2.1 Environment

Neither `cargo` nor `npm` on the host: everything goes through Docker. On the development machine, `docker compose run` fails; use `docker run --rm --network host`. Typical command for the back, from the root of the repository:

```bash
docker run --rm --network host -e CARGO_HOME=/usr/local/cargo -e OMP_NUM_THREADS=1 \
  -v "$PWD/back:/app/back" -v "$PWD/docs:/app/docs" -v "$PWD/scripts:/app/scripts:ro" \
  -v "$PWD/front/src/fixtures/gaslib11:/app/front/src/fixtures/gaslib11:ro" \
  -v gazsim_cargo-registry:/usr/local/cargo/registry -v gazsim_cargo-git:/usr/local/cargo/git \
  -v gazsim_back-target:/app/back/target -w /app/back gazsim-back:latest \
  cargo test -p gazflow-core --test nova_search
```

- NoVa functions require IPOPT: add `--features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt`.
- `back/dat` (GasLib suite) is not versioned; `scripts/fetch_gaslib.sh` installs it.
- `cargo fmt` is not installed in the image: follow manual style.
- Front: image `gazsim-front:latest`, volume `gazsim_front-node-modules`.

### 2.2 Discipline

- A lot = a branch = a sequence of atomic commits. Messages in French, infinitive form ("Assemble the active regulator..."), no attribution line.
- Never relax an assertion or a tolerance to pass a test. If an existing test fails, it is information: understand why before touching the test.
- Any modification of physical or numerical laws is accompanied by a test and an update of the corresponding `docs/science/model/` entry, `docs/science/limitations.md` if the error appears there, and the list of open errors at the end of `docs/plans/plan-noyau-v2-lots.md`.
- Any modification of the API modifies `docs/contracts/openapi-v2.yaml`, then the front types are regenerated. `scripts/check-openapi-v2.py` must pass.
- No invented data in the repository. A missing value in a public dataset remains missing; user assumptions are declared in the study with their source.
- If a lot turns out larger than expected or touches a law in a way not described here: stop and report, do not improvise.
- Calculations exceeding two minutes run in the background, output directed to a file; read only the end of the file.

### 2.3 Regression safeguards

To be passed at the end of each lot. These are the acquired results that no lot must degrade.

| Safeguard | Control or file | Expected result |
|---|---|---|
| Lint | `cargo clippy --workspace --all-targets` (with and without IPOPT) | No warning |
| Back tests | `cargo test --workspace` | 332 tests or more without IPOPT, 353 or more with IPOPT, 0 failure |
| Reference transient | `gazflow-core/tests/transient_reference.rs` | Fingerprint identical bit by bit as long as the lot does not explicitly state otherwise |
| GasLib-11 demo | `scripts/validate-nominations.py` | Daily demo verified by bypass, peak demo verified with stations in service |
| Validation matrix | `scripts/validation.sh`, `docs/science/validation/README.md` | 25 comparisons, 24 successful, no new failure |
| API contract | `scripts/check-openapi-v2.py`, `gazflow-server/tests/api_v2.rs` | Valid, real responses conform |
| Front | Tests and build of the front | 250 tests or more, build without error |

A lot that intentionally changes a reference result explicitly states this in its commit and in the model sheet, with both old and new values

### 2.4 Measurement

Two benches serve as judges. Note them before and after each lot that affects them

- **NoVa**: `cargo run --release -p gazflow-io --example nominated_study --features gazflow-io/nlp-ipopt` on GasLib-582 `mild_618` and GasLib-135. Record: number of assembled combinations, normalized sum of violations, status. Initial values: 582 → 4 out of 76, sum 1.348, `not_found`; 135 → sum 0.0794, `not_found`.
- **Transient**: `cargo bench -p gazflow-io --bench d14_full_networks` (variables `GAZFLOW_D14_ESTIMATOR`, `GAZFLOW_D14_MAX_STEP`, `GAZFLOW_D14_DUMP`). Initial values on GasLib-135, 24 h, maximum step 300 s, 8 threads: 11.2 to 11.7 s by default (1,728 stages), 3.5 s with embedded estimator (580 stages). Measure on a quiet machine, three passes, keep the median.

A decreasing sum of violations is not a success in itself: on 135, 0.103 → 0.079 was another local point, not a physical gain. The only success of a NoVa lot is a point **verified by replay** or a more accurate diagnosis.

## 3. Project A: nominations on large networks

Mandatory preliminary reading: `docs/science/validation/diagnostics/gaslib582-nomination-feasibility/README.md` (source study, confrontation table and tests E1 to E10) and `docs/science/model/08-nova.md`.

Current architecture:

- `gazflow-core/src/nova/enumerate.rs`: `Alternative { id, switches }`, alternative groups, configuration budget.
- `gazflow-core/src/nova/search.rs`: `search(...)`, `StudyOptions`, journal `ConfigurationAttempt { label, choices, verified, reason, scaled_violation_sum }`.
- `gazflow-core/src/nova/nlp.rs` and `assembly/system/nlp.rs`: NLP (IPOPT), phase 1 of violation minimization.
- `gazflow-core/src/nova/verify.rs`: hydraulic replay independent, `FuelAllowance`, `Tolerance`.
- `gazflow-io/src/v2/gaslib/decisions.rs`: `decision_alternatives(...)` transforms the groups of `.cdf` into alternatives.
- `gazflow-io/examples/nominated_study.rs`: end-to-end study on GasLib cases.

### A1. Active regulator with fixed pressure drop

**Objective.** Assemble a regulator (`controlValve` GasLib) in active mode, in steady state, transient, and in NLP, with constant inlet and outlet losses of Δp, without reference flow.

**Why.** GasLib publishes `pressureLossIn` and `pressureLossOut` as fixed losses in active mode. The solver converts them into quadratic coefficients, requiring a reference flow (`OpenLoss::from_fixed_loss` in `elements/regulator.rs`, function `terminal` in `elements/active.rs`, error "positive fixed regulator loss requires a reference flow and source"). Without this flow, 21 of 23 regulators among 582 are forced into bypass and 12 combinations fail to assemble. Test E10 of the study, with a test reference flow, reduces the sum to 0.36: this is the most cost-effective constraint. The same constraint blocks 113 regulators in GasLib-4197.

**Procedure.**

1. Read `elements/regulator.rs` (law, `OpenLoss`), `elements/active.rs` (construction, `terminal`), the entry `docs/science/model/03-elements.md` and the diagnosis `docs/science/validation/diagnostics/gaslib4197-fixed-loss-branches/`.
2. Introduce a second terminal loss form, for example `TerminalLossModel::Constant { pressure_loss_pa }` alongside the quadratic form. The active regulator law becomes: regulated pressure applied between `p_amont − Δp_entrée` and `p_aval + Δp_sortie`. The opening condition becomes `p_amont − p_aval ≥ Δp_entrée + Δp_sortie`.
3. Reuse the already validated regularization of fixed loss resistance (`PassiveElement::residual`, branch `Resistance::FixedLoss` in `elements/passive.rs`): the sign follows the flow via `ṁ/√(ṁ² + ε²)`, and the loss vanishes at zero flow. Do not write a second regularization.
4. Semantics of modes, to be written in the entry: in bypass, the fixed loss does not apply (GasLib convention); closed, zero flow; active, fixed loss. When the setpoint cannot be maintained (regulator fully open), the fixed loss remains applied.
5. Check the treatment of zero flow in `assembly/system.rs` (`is_fixed_loss`, `zero_flow_residual`, test `initializer_has_no_arbitrary_fixed_loss_at_equal_reference_pressures`) and extend it to the regulator: initialization with equal pressures must not introduce arbitrary pressure losses.
6. Link the constant form into the NLP (`assembly/system/nlp.rs`): the number of lines of a regulator must not depend on its state, otherwise the index overflow correction observed in December will reappear.
7. Import GasLib (`gazflow-io/src/v2/gaslib/network.rs`): `pressureLossIn/Out` from a `controlValve` become the constant form. `internalBypassRequired=1` means "bypass to represent", not "bypass imposed": remove the forced bypass in `nominated_study.rs` (it will be replaced by alternatives in lot A4).
8. The quadratic form with reference flow remains available for sets that declare it.

**Acceptance tests.**

- `gazflow-core/tests/regulation_contract.rs` (or a new `regulator_fixed_loss.rs`): a source segment – active regulator – sink with Δp_entrée = 0.5 bar, Δp_sortie = 0.3 bar; the downstream pressure holds the setpoint, the total pressure drop equals the expansion plus 0.8 bar to within 1 Pa, for three flow rates including one close to zero.
- Same case in reverse direction of the link: identical result (independence to orientation).
- Zero flow: no loss, no factorization failure.
- Derivatives: comparison of the AD Jacobian to a complex or central finite difference, relative error < 1e-7 (follow the existing `elements_l4.rs` test model).
- `gazflow-io/tests/l3_contract.rs`: the test `gaslib4197_needs_declared_densities_and_lacks_loss_reference_flows` must be revised: the part "losses without reference flow" is no longer a deficiency. Rewrite to retain only the density parts, and state this in the commit.
- NoVa benchmark 582: the 12 combinations that previously failed due to "active regulator with fixed loss" now pass. Record the new best sum.

**Documentation.** `03-elements.md`, `limitations.md`, diagnostic `gaslib4197-fixed-loss-branches`, list of open discrepancies.

**Traps.** Constant loss makes the residual non-differentiable at ṁ = 0 without regularization; it also creates a pressure jump when a regulator transitions from active to bypass, which is intended but may hinder continuation: keep discrete modes, do not smooth between modes.

### A2. Isolated component in NoVa

**Objective.** A configuration in which a station is stopped or valves are closed to isolate a part of the network should be assembled and accepted, rather than being rejected by "active component requires an explicit fixed pressure". 60 out of 76 combinations among 582 cases trigger this rejection.

**Procedure.**

1. The rejection originates from `Network::validate` (`network/validate.rs`, around line 225): each connected component, after removing closed elements, must contain a fixed pressure. This is correct for direct calculation. For the NLP, pressure is a bounded variable: no reference is required.
2. First verify: where NoVa calls this validation (likely during the construction of conditions for each configuration in `nova/search.rs` or `nova/nlp.rs`), and whether `require_pressure` can already be disabled.
3. Classify each component without a pressure reference:
   - **Dead**: all its boundaries are assigned zero flow. It is excluded from the NLP and from replay, and reported as "out of service" in the report.
   - **Alive**: it carries non-zero flows. Its mass balance is then a necessary condition to test before any calculation: if the sum of the assigned flows within the component (including bounds) cannot cancel out, the configuration is infeasible by mass balance; record this with an explicit reason and do not launch IPOPT.
   - **Alive and balanceable**: assemble the NLP without pressure reference for this component.
4. For replaying a live component, a reference is required: take the pressure at the NLP node in a node of the component (deterministic choice: the node with the highest incoming flow rate, or, in absence, the first one by identifier order), fix it, and release the flow at this boundary. The replay then checks that the released flow returns to its nominal value within tolerance. Publish this choice in the report (`replay_references`).
5. Do not modify the validation of direct calculation: a steady-state configuration without pressure reference remains valid in `ill_posed`.

**Acceptance tests.**

- `gazflow-core/tests/nova_search.rs`: network with two zones connected by a station; station stopped, each zone balanced → case verified, two replay references published.
- Same network, zones not balanced → replay attempt rejected with reason "mass balance of component", without calling IPOPT (verify by absence of phase 1 report).
- Zone with zero flows → excluded, case verified for the remainder.
- GasLib-11 Demo: The "stop" alternatives must now be assembled; they should only be reintroduced in `demoNominations.ts` if verified.
- NoVa Benchmark 582: Count the combinations that transition from "not assembled" to "judged".

**Traps.** An NLP without a pressure reference has one pressure degree of freedom per component if no bounds are imposed: ensure that pressure bounds exist on these components, otherwise add a weak, documented preference (e.g., the lowest allowable pressure) to the criterion so that the point is determined.

### A3. Load sharing among parallel stations

**Objective.** Parallel stations with the same pressure setpoint should yield a well-posed direct calculation, instead of the current `ill_posed` status.

**Status.** The diagnostic exists (`assembly/structure.rs`, `steady/mod.rs`, test `gazflow-core/tests/steady_station_parallel.rs`). NoVa's reexecution already issues commands for flow splitting. The rule is missing in the direct calculation.

**Procedure.**

1. Model choice to be written in `docs/science/model/` (station list): in a group of parallel stations (same suction and discharge nodes after contraction) sharing the same setpoint, one station retains the pressure setpoint, the others receive a flow-splitting equation (`ṁ_i = w_i · Σ ṁ`). Default weight: equal. Weights declarable by the study (`load_sharing`), e.g., proportional to nominal flow rate.
2. Detect groups in `assembly/structure.rs`, where the current diagnostic names them. Replace, for "follower" stations, the control line with the splitting line. The number of lines per station remains unchanged.
3. When a station in the group is taken out of service (stop, bypass, envelope limit), it exits the sharing: weights are renormalized over the remaining stations. First check: how the station rule (`elements/station/law.rs`) signals a state change, so that the sharing follows accordingly.
4. Publish in the result the group, the leader, and the weights.
5. Align NoVa reexecution commands with this same rule, to ensure only one definition of splitting exists in the code.

**Acceptance tests.**

- `steady_station_parallel.rs`: the current case `ill_posed` converges; two identical stations each carry half the flow rate within 1e-9; three stations with weights 2/1/1 carry 50%, 25%, 25% respectively.
- When a station in the group is stopped: the others share the flow, and the calculation converges.
- Different setpoints within the group: unchanged behavior (no imposed sharing).
- The current test `parallel_stations_with_one_pressure_setpoint_are_reported_as_ill_posed` is replaced, not silently removed: state this in the commit.

### A4. Regulator operating modes and station configurations as alternatives

**Objective.** Allow NoVa to select the operating mode of each regulator (active, bypass, closed) and the configuration of each station (`config_n` from `.cs` GasLib), within the limits published by `.cdf`.

**Procedure.**

1. `gaslib/decisions.rs`: verify what `decision_alternatives` already reads for the `controlValve` and stations within `.cdf` (modes and configurations are published by decision). Complete the `switches` of alternatives to specify the regulator mode and the station configuration identifier.
2. For a regulator absent from all groups in `.cdf`: a dedicated group with two alternatives (active, bypass) if `internalBypassRequired=1`, one alternative (active) otherwise.
3. The number of combinations explodes: do not increase the default budget. Lots A5 and A6 are used to select which combinations to try. In the meantime, order: first combinations of `.cdf` with active regulators, then variants.
4. The parallel configuration of station 5 ("undetermined load sharing") must be assembled via A3.

**Acceptance tests.**

- `gazflow-io/tests/l9_nomination.rs`: on GasLib-582, the number of alternatives per group and the presence of regulator modes; a given combination from `.cdf` produces exactly the expected commands (compare to a manually written list for a group).
- NoVa benchmark 582: total number of combinations assembled, best objective function value. Test E10 from the study (0.36) must be recovered or improved without reference flow.

### A5. Mass balance filter before the NLP

**Objective.** Eliminate infeasible combinations without nonlinear calculations, based solely on mass conservation, and explain why. The study shows that the decision deadlock in `d2_2_1` is detected solely by the mass balance.

**Procedure.**

1. New module `gazflow-core/src/nova/screen.rs`. Input: network, configuration (closed elements, imposed flow directions for valves, active regulators, and stations), nomination with flow rate bounds. Output: feasible or not, and if not, the cut that proves infeasibility.
2. Formulation: a feasible flow problem with bounds. Each open arc has a capacity (flow bounds of the element, one-way direction for a valve, an active regulator, or a station); each boundary has its named bounds. Solve using a maximum flow with lower bounds (classical transformation into circulation). No new dependencies: a Dinic's algorithm on a few thousand arcs is sufficient and fits in less than 200 lines.
3. In case of failure, the minimal cut provides the set of nodes in surplus or deficit and the saturated arcs: this is the reason to record in `ConfigurationAttempt.reason` ("the zone {…} must evacuate X kg/s and has only Y kg/s of outgoing capacity via {…}").
4. Call the filter in `search` before assembling the NLP. A rejected combination is logged but not counted in the configuration budget.
5. The combustible gas: with `AnchorCoversFuel`, extend the bound of the anchor for the maximum possible consumption of operational stations.

**Acceptance tests.**

- Unit tests for flow: feasible case, infeasible case by cut, lower bounds, one-way direction.
- `nova_search.rs`: a configuration that leaves a producing zone blocked is rejected via the named cut, without calling IPOPT.
- Property: every configuration currently verified (GasLib-11 demos) passes the filter. The filter must never reject a feasible point: it only tests a necessary condition.
- NoVa benchmark 582: total study time, number of combinations rejected by the filter.

### A6. Exploration order by relaxation

**Objective.** First try the most promising combinations, so that a few dozen NLPs suffice for 582.

**Framework.** The reference literature (Schmidt et al., Pfetsch et al.) treats discrete decisions through a first-stage mixed integer program followed by an NLP. This lot does not aim at a complete MILP. It aims at a score per combination, computed quickly, to order the enumeration.

**Procedure.**

1. For each combination passing filter A5, solve a convex relaxation of the network: variables `π = p²` at nodes and flows on arcs; pipes using the relaxed Weymouth equation `π_i − π_j ≥ k·ṁ·|ṁ|` in the direction of the filter flow; stations using a compression rate bound; active regulators using `π_aval ≤ π_amont`. Criterion: sum of pressure bound violations.
2. Implementation without new dependency: reuse IPOPT on this small convex problem (hundreds of variables, convergence in a few tens of iterations) via the `nova/nlp/` interface. First verify: cost of a call on 582; if it exceeds one second, linearize Weymouth around the filter flow.
3. Sort combinations by increasing score, then spend the NLP budget in this order. Publish the score in the log (`relaxation_score`).
4. Guard: the score orders, it does not eliminate. Only the balance filter eliminates.

**Acceptance tests.**

- On a a test network with 4 combinations, among which only one is feasible, and the feasible combination is selected first.
- On GasLib-11 demonstrations, the verified configuration is among the first two.
- NoVa benchmark 582 and 135: rank of the best known combination; final result.

**Exit criterion for phase A.** One of the two, to be observed on the benchmark:

- a point **verified by replay** on `mild_618` or on another published nomination of 582 (try several: the literature solves only 394 out of the 500 nominations of 582 at the first stage, and no source states that `mild_618` is feasible);
- otherwise, a report that names, for each combination, the reason for its rejection (balance, relaxation, NLP, replay), without any combination labeled "non-assembled".

If neither of the two is achieved after A1 to A6, the next step is a true first-stage mixed integer programming (MILP) on decisions, with a solver such as HiGHS. This is an architectural and dependency decision: stop and submit it, do not proceed alone.

### A7. Server and front exposure

**Objective.** Make accessible via the API what the core knows how to do: fuel gas option, alternative decision paths, complete log.

**Procedure.**

1. `gazflow-server/src/api/v2/nova.rs`: accept `fuel` (`fixed` | `anchor_covers_fuel`) in options; accept generic groups of alternatives (not only stations); return `choices`, `reason`, `relaxation_score`, `replay_references` and load sharing.
2. `docs/contracts/openapi-v2.yaml`: examples, regeneration of front types.
3. Front (`StudiesV2Page.vue`): readable table of attempts (configuration, status, reason), selection of the fuel option.

**Acceptance tests.** Tests of `api_v2` for each new field; `check-openapi-v2.py`; tests of the front.

### A8. Diagnosis of a zone without pressure reference

**Objective.** When the steady-state fails because a zone with a load is not connected to any fixed pressure via shut-down components, identify and name the zone and the components involved.

**Procedure.** The diagnosis depends on the iteration (a station stops because the setpoint is below the suction level: `compression_target_below_suction`). At failure in factorization within `steady/mod.rs`, recalculate the components by removing components whose law is at shut-down at the current iteration; any component without a fixed pressure and with a non-zero boundary flow rate is reported in `SolveError::IllPosed { reason, objects }`.

**Acceptance Test.** Reproduce on a small scale case 582: a station with a suction setpoint (55 bar) below the initial suction pressure (88 bar) feeding a zone with demand. The status `ill_posed` identifies the zone and the station.

### A9. Closure of a station whose setpoint requires p₂ < p₁

**Objective.** A station with a suction, flow, or velocity setpoint that would require suction below the suction level must close (as already done by the suction setpoint), instead of being published as "in service, out-of-envelope".

**Known Background.** A first attempt with margin in the residual (role `NonnegativeHead`, commit `43ae81b`) was canceled (`c9e2b70`): it caused loss of the verified point in the peak demo and convergence of the steady-state on GasLib-11. Do not reproduce it identically. Read the two commits before starting.

**Recommended Procedure.** Handle shutdown outside of Newton's method within the state loop: after convergence, if a station in service has `p₂ < p₁`, switch its state to "closed by valve" and resolve again, with a hysteresis rule to avoid oscillations (only reopen if the closed point gives `p₁ < p₂` on the network side with a margin). First verify: the existing state mechanism (`gazflow-core/tests/station_state.rs`, `elements/station/law.rs`) and how it handles the suction setpoint, to extend rather than duplicate it.

**Acceptance tests.** One case per type of setpoint (aspiration, flow rate, velocity) where the setpoint requires `p₂ < p₁`: the station is closed, flow rate is zero, status is explicitly defined. The safeguards of section 2.3 pass, including GasLib-11 demos: this is the criterion that caused the first attempt to fail;

## 4. Site B: transient velocity

Preliminary reading: `docs/science/model/07-numerics.md` (scheme TR-BDF2, section "Budget D14"), `gazflow-core/src/transient/step_control.rs`, tests `transient_reference.rs` and `transient_estimator.rs`.

State: TR-BDF2 (γ = 2 − √2), time step control by doubling (6 stages per step) by default; embedded estimator by Hosea and Shampine available as an option (`step_control.error_estimator = embedded`, 2 stages per step). Measured profile over 12.6 s: Newton 7.0 s, results 1.5 s, balances 0.5 s. Factorization is already reused (2 factorizations in the study).

### B1. Robust embedded estimator, then by default

**Objective.** Make the embedded estimator the default mode, reducing the number of stages by a factor of three.

**Why it is still an option.** Higher rejections, failure at very tight tolerance on the `transient_reference` network, no stiffness filter.

**Procedure.**

1. Add the stiffness filter by Hosea and Shampine: the raw `est` estimate is replaced by the `(I − d·h·J)·est_filtrée = est` solution, using the already factored iteration matrix from the stage. This is an additional triangular solve per step, without new factorization. Without this filter, the estimate overvalues errors in stiff modes, leading to rejections and failure at tight tolerance.
2. First verify: that the stage factorization is accessible from `error_estimate`/`embedded_estimate` (otherwise, bring up a handle from the stage solver), and that the factored matrix is indeed that of the same `d·h`.
3. Re-run the documented failure case (Courant floor on the `transient_reference` network) and demonstrate that it passes.
4. Compare both estimators on all `transient_*` tests: trajectories within required tolerance, number of steps, rejections.
5. If everything passes: switch the default of `ErrorEstimator` (`gazflow-core/src/options.rs`) to `Embedded`, keep `step_doubling` as an option. This change modifies the fingerprint of `transient_reference`: regenerate it once, in a dedicated commit reporting the maximum deviation between old and new trajectories, normalized to tolerance.

**Acceptance tests.**

- `transient_estimator.rs`: the case failing at tight tolerance now converges; the number of rejections with filter is less than or equal to that of doubling steps on reference cases.
- Convergence order: on a smooth solution case, global error versus tolerance follows the expected slope with both estimators.
- Benchmark D14 GasLib-135: median time, number of stages, rejections. Target: less than 4 s by default.

**If the filter is insufficient.** Leave the option as is, document what was tried, do not switch the default.

### B2. Newton cost per stage

**Objective.** Reduce the 7 s of Newton iterations. Joint target with B1: 2 s on benchmark D14.

**Approach.** Measure before modifying.

1. Profile a passage through the benchmark (flow counters per phase already present in `d14_full_networks`, or `perf` in the container) to separate: residual evaluation, Jacobian assembly (automatic differentiation), linear search, triangular solution.
2. Ideas, to retain based on the profile:
   - **Modified Newton:** Re-assemble the Jacobian only if convergence slows down (contraction rate above a threshold), since factorization is already reused.
   - **Stage predictor:** Initialize each stage by extrapolating from previous stages instead of the current state; fewer iterations per stage.
   - **Linear search:** Accept the full step without additional evaluation when the norm is already decreasing.
   - **Newton tolerance linked to step tolerance:** It is unnecessary to converge to 1e-10 for a stage whose admitted truncation error is 1e-4; target a fixed fraction (one-tenth) of the controller's tolerance.
   - **Parallel Jacobian assembly** per cell, as in `map_cells`, while preserving order to remain deterministic.
3. Each idea is a separate commit, with its measurement. A change that alters results beyond the nearest bit (all except ordered parallelism) must remain within the tolerance required by the study and be explicitly reported.

**Acceptance tests.** Safeguards at 2.3; benchmark D14 before and after each commit; a test counting Jacobian assemblies on a fixed case to lock in the gain.

### B3. Order recovery after a discontinuity

**Objective.** Avoid exceeding TR-BDF2 after a step change in control. Currently, only one implicit Euler step precedes restart.

**Approach.** After a declared discontinuity (`transient/schedule.rs`), chain multiple implicit Euler steps of increasing size until the estimator signals a stiff content, then resume TR-BDF2. The number of steps is not fixed: it is determined by the controller.

**Acceptance test.** `transient_acoustics.rs` or `transient_box.rs`: during a step change in valve closure, pressure does not exceed the reference solution envelope by more than the tolerance; the total number of steps does not increase by more than 5%.

## 5. Site C: coverage

### C1. GasLib-4197: outlet flow rates in normal volume

**Objective.** Make GasLib-4197 computable without inventing any data.

**Observation.** The `.net` reports eight normal volumetric densities at sources and none at exits, where flows are published in normal volume. Converting an exit flow to kg/s requires the normal volumetric density of the gas **arriving** at this exit, which depends on the mixture: this is a result of the quality calculation, not a missing input. The second deficiency (fixed losses in pressure regulators) is addressed by A1.

**Procedure.**

1. New form of boundary condition: nominal flow rate in normal volume (`normal_volume_flow`), without declared volumetric density.
2. Coupled solution: fixed-point iteration between hydraulics (mass flow rates) and quality (`gazflow-core/src/quality/`, normal volumetric density of the mixture at each outlet). Initial guess: weighted average of sources by their flow rates. Convergence criterion: outlet mass flow rates vary by less than the mass tolerance. First to verify: what `steady_quality.rs` already couples.
3. Publish in the result the normal volumetric density retained at each outlet.
4. Import: `gazflow-io/src/v2/gaslib/` produces this form when an outlet has no declared volumetric density. Rewrite tests `gaslib4197_needs_declared_densities_and_lacks_loss_reference_flows` and `steady_gaslib4197.rs`.
5. Add 4197 to the catalog only if a steady-state solution converges.

**Acceptance tests.**

- Y-network, two sources with different volumetric densities, one outlet in normal volume: the outlet mass flow rate equals the nominal volume times the mixture's normal volumetric density, within tolerance; mass balance is closed.
- Single source: result identical to the current mass-based form.
- GasLib-4197: import no longer reports any missing data; steady-state result is reported as-is, whether converged or not.

**Reserve.** The convergence of the steady-state solution for 4197 is not guaranteed by this work package: it also depends on the site A (stations, decisions). The criterion of the work package is that the data set is imported and assembled correctly.

### C2. Optional kinetic term in steady state

**Objective.** Provide in steady state the convective inertia term already present in transient convective simulations, to ensure consistency of the initial state of a transient convective simulation.

**Procedure.** Model option (disabled by default) in the pipe law (`elements/pipe.rs`); same expression as in `transient/pipe.rs` with zero time derivative. Pipe specification sheet (`docs/science/model/`).

**Acceptance tests**. At low speed, negligible deviation from the model without the term (bounded); at high speed, comparison with a fine integration of the steady-state mass conservation equation; a transient convective initialisation with the option shows no parasitic transient at the first step.

## 6. Out of bounds

These discrepancies remain open and are not addressed here for the reasons stated.

- **Line and column balancing**: measured without affecting the singularity of 582 (it is structural).
- **GERG (h, s) exact**: only relevant in fine thermodynamic modeling of machines; none of the three missing components depends on it.
- **Complete MILP for discrete decisions**: see the exit criterion of project A.
- **Tolerance of envelopes in `Tolerance`**: cosmetic as long as the replay already applies the solver tolerance.

### Open findings from the 24 December re-read

The [24 December 2026 re-read](../science/relecture-2026-12-24.md), section 3, lists the unaddressed findings with their magnitude and proposed follow-up. In descending order of magnitude: parallel assembly in studies (ING-05), relative floor of local flow error (T3), ring foundation in annular configurations (T2), N-1 bypass (S-2), warnings outside equation-of-state validity ranges (G4, G7), automatic pipe segmentation in steady state (P-4).

## 7. What each work package must deliver

A report of at most 30 lines:

1. branches and commits;
2. what was done, what was excluded and why;
3. files touched;
4. added tests and their results; results of the 2.3 safeguards;
5. measurements before and after on the concerned benchmark;
6. what was not verified;
7. deviations from the current plan.

## 8. Recommended order

1. **A1**, then **A2** and **A3** (independent of each other, to be carried out sequentially as they all affect the assembly).
2. **A4**, then full NoVa benchmark: this is the first point where a verified point on 582 becomes plausible.
3. **A5**, **A6**, then the finding of the exit criterion of project A.
4. **B1**, **B2**: independent of site A, can be carried out in parallel on another branch (they only involve `transient/` and the stage solver).
5. **A7**, **A8**, **A9**, **B3**.
6. **C1** after A1; **C2** when desired.

After each numbered step: full safeguards, update of `docs/plans/plan-noyau-v2-lots.md` (open discrepancies) and `docs/science/limitations.md`.
