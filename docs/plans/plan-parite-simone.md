# Action plan: parity "study tool" with SIMONE

Date: December 6, 2026. Follows [plan-ameliorations-2026-12.md](plan-ameliorations-2026-12.md).

> **Follow-up from December 16, 2026.** The [agent implementation plan](plan-implementation-simone.md) includes the open boundaries, steps 5B and 6, and extends the scope to planning and operation. The 5B proof strategy is updated, while historical technical results remain unchanged.

## 1. Objective and scope

A transport operator engineer must be able to reproduce in GazFlow a study currently conducted in SIMONE: steady state and transient analyses on their real network, with stations and pressure regulators controlled by setpoints and limits, and a day of operation described by profiles and maneuvers.

Outside the scope of this plan: real-time (state estimation on measurement, sliding forecast, leak detection), mechanical dynamics of machines, thermal inertia of the ground.

## 2. Common rules

- The rules from `AGENTS.md` and section 2 of the December plan remain in force: Docker only, no weakened tests, no relaxed tolerance, no invented data, every modified law must have a test and a corresponding `docs/science` document.
- A lot = one agent, one branch, one file scope. The acceptance test is written before the code.
- A lot that becomes a research problem stops and reports. Documented failure is better than workarounds.
- Law design and decomposition: main session. Implementation: Sonnet agents. Opus only for a physically or numerically delicate law, and for final-stage review.
- The complete sequence and validation matrix run once per step, before merging onto `main`.

## 3. Steps

### Step 1 - Scale: make GasLib-4197 computable

**1A. Gas described by global properties (Sonnet).** The 11 sources of GasLib-4197 publish normal density, calorific value, molar mass, critical pressure and temperature, and specific heat coefficients, but no composition. Quality tracking must be able to carry these properties.
- Mixture law at a node: weighted by incoming molar flow rates (`ṅ = ṁ / M`) for `M`, `p_pc`, `T_pc` (Kay rule), molar calorific value, molar specific heat coefficients, and normal density.
- Recommended approach: represent each source as a pseudo-component of the existing transport, rather than implementing a second transport.
- Equation of state: the existing pseudo-critical form (Papay), fed by local mixture properties.
- Acceptance: (a) mixture of two sources with different molecular weights, exact mixture properties at 1e-12 relative; (b) a volume-normalized withdrawal is converted using the local mixture density at normal conditions; (c) mass and energy balance closed on a Y-network; (d) import of GasLib-4197 without the error « requires a composition »; (e) attempt at steady-state convergence over a published case, with a reference pressure declared as a study assumption. If (e) does not converge, publish the diagnosis without any relaxation.

**1B. Robust fixed-loss regulator with zero flow (Opus).** Two documented defects in `docs/science/limitations.md`: Newton stagnates on a flow step from 0 to 2 kg/s in transient mode, and steady-state convergence fails when the pressure drop is within about 100 Pa of the total loss.
- Allowed paths: regularization width expressed in flow rate, declared and documented; continuation on this width; saturation treated by an explicit discrete mode. No smoothing between modes.
- Acceptance: both cases above converge; the test at 1 Pa below total pressure drop remains green without modification; the error introduced by regularization is bounded and published in the documentation.

**1C. Large-scale steady-state initialization (Sonnet, after 1A and 1B).** Only if 1A (e) fails due to initialization: continuation under load (nominated flow rates from 0 to 100%) with restart from the previous point. Acceptance: GasLib-582 and GasLib-4197 converge from default initialization on cases where the problem is well-posed.

### Step 2 - Transient operation

**2A. Fixed step and on-demand results (Sonnet).**
- First verify what already exists: the documentation already mentions a non-adaptive TR-BDF2.
- Operating mode: fixed step, two stages per step, step reduction only on Newton failure, then return to fixed step. The adaptive doubling mode remains the reference.
- Results and balances computed only on the requested output grid.
- Acceptance: deviation from the adaptive mode published in the `transient_reference` cases (pressure and flow, maximum norm); results identical at output instants with and without on-demand computation; measured D14 benchmark runtime before and after, reported without assertion on runtime.

**2B. Restart after discontinuity (Sonnet, after 2A).** After an event declaration, increasing Euler implicit time step followed by return to TR-BDF2. Acceptance: upon an instantaneous valve closure, the overshoot exceeds the existing characterization test tolerance; the number of steps increases by no more than 5%.

**2C. Full day at large scale (Sonnet, after 1 and 2A).** 24 hours on GasLib-582 then GasLib-4197 with a declared suction profile. Acceptance: uninterrupted integration, mass balances closed to existing tolerance, runtime reported.

### Step 3 - Piloted components

Design during main session prior to any work package: a `docs/science/model` sheet defining the mode logic.
- Each pilotable component carries a setpoint (downstream pressure, upstream pressure, or flow) and limits (minimum upstream pressure, maximum downstream pressure, maximum flow, power, and speed for a station).
- The active mode is the one with the most restrictive constraint; mode switching is discrete, with hysteresis, outside Newton, based on the existing station closure model (`steady/station_modes.rs`).
- Station: envelope (pumping, choking, power, speed), quasi-steady-state recycling when the point drops below the pumping line, start and stop by declared ramp duration, combustible gas.

Sonnet work packages: 3A steady-state modes, 3B transient modes, 3C recycling, 3D start and stop ramps. Common acceptance: a benchmark case with analytical solution where the component transitions independently from flow setpoint to pressure limit, then returns.

Design sheet: [10-organes-pilotes.md](../science/model/10-organes-pilotes.md) (inventory §1, selection rule §3, transient §4, benchmark cases C1 to C10 §6). Assumed deviation in the above paragraph: the setpoint/limit selection remains **within** Newton (`min`/projection, already in place and continuous); only valve closure on inversion, start, and stop are discrete decisions outside Newton (section §3.3). Hysteresis applies to mode change detection via control of the transient step (section §4.1).

Common rules for lots 3x: Docker commands according to agent instructions (copy of `gz.sh` into worktree); targeted tests `cargo test -p gazflow-core --test <fichier>`; hydraulic benchmark setup for case studies: ideal gas `IdealGas::with_specific_gas_constant(1750.0, 500.0)`, `T = 300 K`, `PipeFriction::Constant(0.02)`, `EosModel::IdealGas`, as `tests/steady_station_closure.rs::solve_case`; the constant `K = χλL/(DA²)` is recalculated during the test from the formula, never copied alone. A lot does not modify `10-organes-pilotes.md`; if the code contradicts the specification, it stops and reports an error.

**3A. Regulator: setpoint upstream and active limits (Sonnet, 1 day).**
- Files: `back/crates/gazflow-core/src/network/regulation.rs` (`ServiceControl`: `inlet_pressure_setpoint_pa_abs`, `min_inlet_pressure_pa_abs`, `max_outlet_pressure_pa_abs`, `Option<Pressure>`, `serde(skip_serializing_if)`), `src/elements/regulator.rs` (`RegulatorService` with same fields in `f64`; `ServiceMargins`; `margins`: `b = max` excesses from section §3.1; `PressureBranch`: variants `InletSetpoint`, `InletMinimum`, `OutletMaximum`; `mode_of_with_open_loss` publishes argmax), `src/elements/active.rs` (`prepare_active`, conversion `ServiceControl → RegulatorService`), `src/transient/schedule.rs` (arm `RegulationControl::InService` of `blend`, ~line 372: interpolate the three fields with `optional(…, pressure)`), `src/assembly/system/nlp.rs` (literals `ServiceControl` line 1041 and 1047), literals in `gazflow-io` (`benches/support/full_network.rs:481`, `examples/nominated_study.rs:170`, `examples/diagnose_gaslib582.rs:90`, `tests/l9_nomination.rs:88`), `front/src/services/apiV2.generated.ts` (regenerated by `npm run generate:api-v2`), specification `docs/science/model/03-elements.md` (§ Regulator in service and command table).
- Reuse: `NcpMethod::box_bound` / `lower_bound` (`complementarity.rs`), `Real::max`, JSON helpers from `tests/regulation_contract.rs` (`fixed_loss_regulator_with`, `fixed_loss_conditions`, `stamp`).
- Tests: `tests/regulator_limits.rs`: C1 (two operating modes and switching), C2 and its non-regression check with `pressure_setpoint_pa_abs`, C3 (regulated then closed). Tolerances: mass flow rate `1e-6` relative (at ceiling: `1e-9` kg/s), pressure 1 Pa, exact mode. Unit test in `regulator.rs`: no new field, `residual_with_open_loss` identical bit-by-bit to the old formula on a mesh `(p₁, p₂, ṁ)` including `p_régulation = p_ouvert`. `regulation_contract.rs` remains green without modification.
- Pitfalls: network boundaries (`ActiveLimits`, `ServiceLimits`) do **not** become active (GasLib and NoVa depend on them). At equality, `max` must derive the large open excess first (current convention: "the calculation derives `p_ouvert`"). Compile also with `--features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt`; NoVa does not use these fields. New variants of `PressureBranch` are additive in the API (snake_case).

**3S. Station: steady-state proofs of limits (Sonnet, ½ day).**
- File: `back/crates/gazflow-core/tests/steady_station_limits.rs` only.
- Reuse: `station()`, `command()`, `solve_case` from `tests/steady_station_closure.rs` (copy, do not factor), `piston`/`drive` from `tests/station_law.rs` (verify the capacity unit of the engine in `drive`).
- Tests: C4, two operating modes: mode, `active_equation` (`Setpoint` then `MaximumOutletPressure`), `ṁ` relative to `1e-6`, `p_b` 1 Pa, velocity and power `1e-6` relative.
- Trap: no expected production code; if C4 fails, stop and report with diagnostic.

**3B0. Station in transient operation: sampling, holding, fuel (Sonnet, 1 day).**
- File: `back/crates/gazflow-core/tests/transient_station.rs` only.
- Reuse: `config`, `stamp`, `initial_state`, `simulate`, `BoundarySchedule` as in `tests/transient_network.rs::an_automatic_check_valve_mode_change_restarts_even_on_the_first_step`.
- (1) Hold C4 at 40 bar for 3 600 s from steady state. At every sample, the pressures stay within 1 Pa and the flow stays within a relative `1e-6` of the initial state, with no `ModeChange` rejections. (2) Test C9 (fuel). (3) Run C4 on the C5 profile (40 → 43.5 → 40 bar in `c`) and check the values at 7 200 s and 14 400 s and the two changes in `active_equation`.
- Trap: no test has yet run a station in transient operation (velocities, splits and recycling are not in `TransientState`). If (1) fails, stop and report: this is a prerequisite for 3B2, 3B3, 3C and 3D.

**3B1. Hysteresis for detection of mode changes (Sonnet, 1 day).**
- Files: new `back/crates/gazflow-core/src/transient/mode_change.rs` (active set `S` by component, table §4.1; `fn counted_change(before: &ModeSnapshot, after: &ModeSnapshot) -> bool`), `src/transient/mod.rs` (declaration), `src/transient/study.rs` (`ModeSnapshot`: field `station_limits: BTreeMap<String, Vec<StationEquation>>`, `serde(default)`, filled in `from_hydraulics` from `active_limits`; `modes_changed` calls `counted_change`), `src/transient/step_control.rs` (comparison of `full.state.modes != second.state.modes` in `trial`, ~line 588), entry `docs/science/model/07-numerics.md` (§ Schedule and step control, phrase "A mode change detected…").
- Tests: `tests/transient_mode_hysteresis.rs` on setup C2 **with existing pressure setpoint** (`pressure_setpoint_pa_abs = 45 bar`, `flow_setpoint_kg_s = 50`, thus independent of 3A): (a) profile C5 on `p_c` between 40 and 43 bar: two changes counted, values of C2 to 7 200 s and 14 400 s; (b) C6 shifted (maintained at `p_c* = 4 044 659,015 Pa`): at most 1 rejection of `ModeChange`, no accepted ≤ 1.1 × those of maintenance at 40 bar. Unit tests of `counted_change` on table §4.1 (slip through boundary not counted, jump counted, station class change counted). Remain green without modification: `transient_network.rs`, `transient_restart.rs`, `transient_reference.rs` (bit-wise).
- Traps: `StationEquation` does not implement `Ord`: use a duplicated `Vec`, do not touch `station/law.rs`. Do not modify branch `restart` (Euler restart step is accepted without mode test). A restart file without `station_limits` must be deserialized.

**3B2. Closure outside Newton of a station in transient operation (Sonnet, 1 day; after 3B0 and 3B1).**
- Files: `src/steady/station_modes.rs` (extract into `pub(crate)` the selection of candidates and criteria `reversed`/`reopened`, without changing behavior), `src/transient/study.rs` (`TransientState::logic_stopped_stations: BTreeSet<String>`, `serde(default)`, initialized in `initial_state` from `active_equation == BelowSuction`), `src/transient/step_control.rs` (after a converged trial, entry §4.3: enforce `StationControl::Stopped` under sampled conditions by `advance`, `interval_end` line 712 and `sample` line 752; two re-creates at most per time step, then `SolveError::IllPosed`), entry `04-station-control.md` (§ Steady-state closure via inversion, extended to transient), `docs/science/limitations.md` (machine line).
- Tests: `tests/transient_station_closure.rs`: C10. `steady_station_closure.rs` remains green without modification.
- Traps: A closure is a flow rate jump: trigger restart after discontinuity (`smoothing`, as after `jumps_at` in `simulate_observed`). The published result retains the original setpoint, as in steady state. If reopening oscillates despite a margin of 1e-6, stop and report.

**3B3. Common transient acceptance (Sonnet, ½ h; after 3A, 3B0, 3B1).**
- File: `tests/transient_controlled_devices.rs` only.
- Tests: C5 for the regulator (C1: `p_s` 60 → 52 → 60 bar) and C6 (maintain at `p_s*`). Values and tolerances from entry §6.

**3C. Network-level and transient recycling (Sonnet, 1 h; transient part after 3B0).**
- Files: `tests/station_recycle.rs`; `src/elements/station/law.rs` only for a verified local fault (otherwise stop and report).
- Reuse: `single(…, recycle = true)` from `tests/station_law.rs` and values of `declared_recycle_adds_internal_flow_without_changing_the_ports` (1 kg/s net).
- Tests: C7 steady-state (two regimes: mode, `recycle_kg_s`, machine flow rate, power at `1e-6` relative) and transient (ramp of `q`, identity of `q_r = max(0, 2 − m_net)` at each sample to `1e-6` kg/s).
- Trap: the machine flow rate is `m_net + q_r`, not `m_in`; in ideal gas isothermal conditions, the mixture temperature at suction must remain at 300 K (verify, otherwise explain).

**3D. Start-up and shutdown via ramp (Sonnet, 1 h; after 3A and 3C).**
- Files: `src/network/station.rs` (`StationService::ramp_fraction`, validation: `0 ≤ w ≤ 1`, rejection with `SpeedPerS`), `src/elements/station/law.rs` (`setpoint_margin`, table from entry §5.3), `src/transient/schedule.rs` (branch `stations` of `blend`: interpolate `ramp_fraction`, absent ≡ 1, before comparison `intermediate != *b`), literals `StationService` of `gazflow-io` (`examples/diagnose_gaslib582.rs`, `benches/support/full_network.rs`), regenerated OpenAPI types, entries `station-local-law.md` and `04-station-control.md`.
- Tests: `tests/station_ramp.rs`: unit test, `w = 1` identical to bit-level absence of the field for the four setpoints; `w = 0,5` provides the margins of table §5.3; C8 in transient (opening at 900 s to within one time step, values at 7 200 s, stop without rejection).
- Traps: the march is a node `Hold` of `Stopped` toward `InService` at `w = 0` (the jump is already handled by the schedule; do not allow `Linear` between `Stopped` and `InService`). At `w = 0`, the closure by complementarity must be sharp (margin `p₁ − p₂ < 0`); if `p₂ = p₁` exactly, the point is a boundary: document it.

**3E. Step closure (Opus, re-read).** Update `limitations.md` (quasi-steady-state recycling, no localized switch in the step, uniqueness not proven in mesh), the state in `10-organes-pilotes.md` and in this plane; complete sequence and validation matrix once; fusion.

Order and parallelism: wave 1, in parallel on disjoint files: 3A, 3S, 3B0, 3B1. Wave 2: 3B2 (after 3B0 and 3B1), 3B3 (after 3A, 3B0, 3B1), 3C (after 3B0); these three lots are disjoint. Wave 3: 3D (after 3A for `schedule.rs`, after 3C for `station/law.rs`). Then 3E.

### Step 4 - Scenarios

- 4A. Time profiles on all imposed quantities (first inventory required).
- 4B. Conditional events: condition on a computed quantity, action on an organ, delay, hysteresis; detection within the step by reducing the step size.
- Acceptance: a typical day with three maneuvers, one conditional, replayed end-to-end; the triggering instant is reproducible within the step tolerance.

### Step 5 - Data and proof

- 5A. Neutral import format (node tables, pipes, organs, setpoints), documented, with an example. Done: [file](../architecture/import-tables.md).
- 5B. [Public validation protocol](plan-implementation-simone.md) with search for independent measurements or calculations against expected results. The SIMONE documentation determines usage. No proprietary results required.

### Step 6 - Progress: automatic selection of configurations

Pre-determined architectural decision on the first stage in mixed optimization (see December plan, A6). Acceptance: one point verified by replay on a publicly nominated GasLib-582.

## 4. Order and parallelism

1. In parallel: 1A, 1B, 2A (disjoint files).
2. Then 1C if necessary, 2B, 2C.
3. Re-read Opus from the step, complete sequence, fusion.
4. Step 3 after its design sheet; step 4 thereafter; 5A can advance from step 3; step 6 is independent.

## 5. State

State at `6c83bcc`, based on `git log --oneline --first-parent e9ea1b2..HEAD`. Steps 1 to 5A are completed, with the reserves below; the overall verification of step 3 (3E) is green: 460 tests without IPOPT and 499 with, 3 ignored.

| Lot | Status |
|---|---|
| 1A (gas by global quantities), 1B (exact fixed losses of the regulator), 1C (first steady-state GasLib-4197 complete) | Merged. Reserve: the steady-state 4197 is based on "all-open" controls and a reference pressure, which are study assumptions, not published data; 698 pressures out of 4,197 exceed their published bounds |
| 2A (imposed step and requested results), 2B (restart after discontinuity) | Merged, with the correction of the step control after rejection. Supplement from December 15, 2026, [outputs on demand available in API v2](../architecture/api-v2.md#transient-calculations-over-http-and-websocket) and the interface. Restart after discontinuity is demonstrated only in adaptive mode with a very loose tolerance |
| 2C (full day) | Merged for GasLib-582 only, on a synthetic low-flow scenario |
| 2D (global gas in transient mode) | Merged, validated on a two-source Y; thermal coupling and tables rejected |
| Step 3: 3S, 3A, 3B0, 3B1, 3B2, 3B3, 3C, 3D | Merged (steady-state limits, upstream setpoint and regulator limits, operating station, mode hysteresis, closure on inversion, regulator pilot acceptance, recycling, start/stop by ramp). Reserves: quasi-steady recycling, mode switching localized to step size, uniqueness not proven in a mesh with multiple piloted components |
| 3E (closure of step 3) | Completed: overall verification green (460 tests without IPOPT, 499 with, 3 ignored) |
| Step 4A (inventory of temporal profiles) | Completed: pressure and flow profiles at nodes, regulator and station setpoints (ramp or hold), organ opening and closing (hold), station start/stop, acceptance tests and injection temperatures (hold); no simple missing data found. Outside profiles: fractional opening of a standard valve (binary; `EffectiveCv` for a Cv valve), imposed quality in ramp mode |
| Step 4B (conditional events) | Done, `transient_events.rs`; adaptive step limited as for programmed maneuvers ([reference](../science/model/07-numerics.md#conditional-events-step-4b)) |
| Step 5A (neutral import format) | Done: CSV tables (`gazflow-tables/1`), importer `gazflow_io::v2::tables`, GasLib exporter to tables, examples `docs/testing/corpus/synthetic/tables-{three-nodes,gaslib-11}`, test `tables_import.rs`; limits in the [reference](../architecture/import-tables.md) and [limitations.md](../science/limitations.md) |
| GasLib-4197 Day | Open. The dead zone, the inverse CFL floor, and the class oscillation of `compressorStation_6/7` are lifted. The current obstacle is the growth of quality parcel count (approximately 5,000 per hour): neighboring parcels differ by 10⁻⁶ to 10⁻³ in molar fraction, no two are identical, and only a numerical diffusion-based fusion, not retained without decision, would bound them. The series no longer retains the state of each step (`retain_outputs_only`); the last 24-hour launch has disappeared without result |
| Adaptive step limit after maneuver | Open: in adaptive mode, a maneuver (regulator C1 ramp, event action) may require a step below the monotonicity floor; the imposed step is the qualified mode |
| Step 5B (public validation) | Restart in lots A02, A05 and B05, then in acceptance tests F1 to F4. Direct numerical parity with SIMONE remains outside the protocol. |
| Step 6 (automatic configuration selection) | Waiting for architectural decision |
