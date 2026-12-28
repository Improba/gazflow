# Actuated components: setpoint, limits, and mode selection.

Design specification for step 3 of the [SIMONE parity plan](../../plans/plan-parite-simone.md). It defines the logic of regulator and station operating modes in both steady state and transient conditions, and the acceptance test cases. The existing local laws remain those defined in the [elements](03-elements.md), [pilot station](station-local-law.md), and [station controls](04-station-control.md) sheets. The mechanical dynamics of machines and controller dynamics (response time, anti-pumping dynamics) are outside the scope.

**Status.** The lots 3A to 3D of step 3 have been implemented: upstream setpoint and active regulator limits, station limits, station in transient operation, hysteresis for mode change detection, transient reverse closure, network-level recycling, start/stop by ramp. Sections 1, 3, and 6 are retained in their original design formulation: the section 1 inventory describes the state as of December 6, 2026, prior to these lots, and the mentions "new" or "to be proven" refer to what has been implemented since. Current fields and tests are located in [03-elements.md](03-elements.md), [04-station-control.md](04-station-control.md), and [station-local-law.md](station-local-law.md).

## 1. What existed (inventory as of December 6, 2026, prior to lots 3A to 3D)

| Behavior | Regulator | Station |
|---|---|---|
| Downstream pressure setpoint | `RegulatorService::pressure_setpoint_pa_abs`, staticity `droop_pa_per_kg_s` | `StationSetpoint::OutletPressurePaAbs`, also `PressureRatio` |
| Upstream pressure setpoint | **Absent** | `StationSetpoint::InletPressurePaAbs` |
| Flow rate setpoint | `flow_setpoint_kg_s`, ceiling `max_flow_kg_s` | `StationSetpoint::InletMassFlowKgS`, `SpeedPerS` |
| Minimum upstream pressure, maximum downstream pressure | `ServiceLimits`: **posterior control only** (mode `OutsideTechnicalLimits`), not an active limit | `ActiveLimits::inlet_min_pressure_pa_abs`, `outlet_max_pressure_pa_abs`: **active limits** |
| Maximum flow rate | Ceiling `min(max_flow, flow_setpoint)` in bound complementarity (`box_bound`) | `link.mass_flow_bounds_kg_s.max` (margin `MaximumInletFlow`) |
| Power, speed, choking, pumping | Not applicable | Margins `MaximumPower`, `MaximumSpeed`, `Choke`, `MinimumSpeed`, `Surge` (`station/law.rs`) |
| Mode selection | In Newton: `a − Proj[0,u](a − b)` with `b = (p₂ − min(p_ouvert, p_régulation))/p_échelle` (`regulator.rs::margins`, `residual_with_open_loss`) | In Newton: `0 ≤ m ⟂ −c ≥ 0`, `c = min` of normalized margins (`station/law.rs`, control line) |
| Pressure inversion closure | Complementarity (mode `AutomaticClosed`) | Pressure setpoint: complementarity; suction setpoints, flow rate, velocity: **Newton loop excluded, steady-state only** (`steady/station_modes.rs`, reopening margin 1e-6, at most 32 switches, cycle detected) |
| Recycling | Not applicable | In Newton: recycling flow rate complementary to the smallest low margin (`compression_domain`, role `MachineLower`); tested **locally only** (`station_law.rs::declared_recycle_adds_internal_flow_without_changing_the_ports`) |
| Combustible gas | Not applicable | Suction withdrawal or at a declared node, declared or calculated PCI (`steady_l5c.rs::station_fuel_uses_the_local_suction_or_external_recipe_without_an_override`); transient quality tracking (`transient/quality.rs`) |
| Start and stop | Controls `ForcedClosed`, `ForcedBypass`; setpoint ramps `InService → InService` by schedule | controls `Stopped`, `ForcedBypass`; the schedule **rejects** a ramp between `Stopped` and `InService` (`schedule.rs::blend`, error "incompatible") |
| Parallel sharing | Static behavior | `assembly/system/sharing.rs`: leader and weight, recalculated at each iteration |
| Transient | Same local law at each implicit stage; mode change detected by exact comparison of `ModeSnapshot` (`study.rs::modes_changed`); attempt rejected (`Trial::ModeChange`); restart via implicit Euler on a step divided by the maximal ratio (`step_control.rs`) | Same; **no transient test with a station in service** (only `transient_network.rs::forced_open_station_bypasses_preserve_balance_when_contracted`, forced bypass) |

What was missing then (implemented since, see above state):

1. Regulator: upstream pressure setpoint, and upstream minimum or downstream maximum pressure as **active control limits**.
2. Station: pressure inversion closure does not exist in transient.
3. Transient: mode change detection compares exact enumerations; a boundary reading (`FlowPressureBoundary`, `Coincident`, simultaneous limits) that oscillates with solver noise rejects each step upon oscillation. No hysteresis.
4. Station: start and stop via declared duration ramp.
5. Missing proofs: station in service in transient, network-level and transient recycling, transient mass balance with combustible gas.

## 2. Data model

Principle: **limits are hard, setpoint is soft.** The component holds its setpoint as long as no limit is reached; once a limit is reached, it replaces the setpoint; if no point with positive flow satisfies all limits, the component closes and identifies the limiting constraint. No declared priority between limits is required: at solution, all limits are simultaneously respected, and all jointly reached limits are published. A priority field would be contradictory with hard limits; it is not introduced. For equalities, the publication order follows enumeration (`StationEquation`, `PressureBranch`).

### Regulator (additions, all optional, absent by default)

In `network::regulation::ServiceControl` (scenario control, serialized) and `elements::regulator::RegulatorService`:

| Field | Role | Normalized excess `e_k` (positive = violation) |
|---|---|---|
| `pressure_setpoint_pa_abs` (existing) | Downstream setpoint | `(p₂ − p_régulation)/p_s` |
| (existing) large opening pressure | Physical | `(p₂ − p_ouvert)/p_s` |
| `max_outlet_pressure_pa_abs` (new) | Downstream limit | `(p₂ − p₂_max)/p_s` |
| `inlet_pressure_setpoint_pa_abs` (new) | Upstream setpoint (upstream pressure regulator) | `(p₁_cons − p₁)/p_s` |
| `min_inlet_pressure_pa_abs` (new) | Upstream limit | `(p₁_min − p₁)/p_s` |
| `flow_setpoint_kg_s`, `max_flow_kg_s` (existing) | Ceiling for `u = min(...)` | Box bound |

The network technical limits (`ActiveLimits::inlet_min_pressure_pa_abs`, `outlet_max_pressure_pa_abs`, `ServiceLimits`) **retain their current meaning** of post-hoc control: importing them as active limits would alter GasLib and NoVa results. Only new control fields are active. An upstream and downstream setpoint can coexist; the more restrictive one governs (classic min/max selector for pressure regulators).

### Station (addition)

In `network::station::StationService`: `ramp_fraction: Option<f64>`, in `[0, 1]`, absent ≡ 1. It modulates the setpoint (section 5.3). Existing station limits remain unchanged.

Compatibility: fields `#[serde(default, skip_serializing_if = "Option::is_none")]`; existing structural literals must receive the new fields or `..Default::default()` (see plan, pitfalls). OpenAPI types at the front end are regenerated (`npm run generate:api-v2`, controlled by `scripts/ci.sh` step 5b).

## 3. Rule for mode selection

### 3.1 Formulation

Regulator in service, `a = ṁ/ṁ_s`, `u = min(flow_setpoint, max_flow)/ṁ_s` (or `+∞`):

```text
b = max_k e_k      (sur les excès déclarés, dont toujours p₂ − p_ouvert)
r = a − Proj_[0,u](a − b) = 0     (ou r = min(a, b) sans plafond)
```

Reading: `a = 0, b > 0` closed; `0 < a < u, b = 0` mode is `argmax_k e_k`; `a = u, b < 0` flow at ceiling; `b = 0` with two `e_k` nulls, boundary published with both. For existing excesses only, `b` coincides with current `p₂ − min(p_ouvert, p_régulation)`: the current law is a particular case, bit by bit.

Station in service (existing, unchanged): `0 ≤ m ⟂ −c ≥ 0`, `c = min_k r_k`, `r_k` margins normalized (positive = acceptable). The same rule applies to `c = −b`.

### 3.2 Well-posed (argument, not a general proof)

For a single organ between two passive networks, increasing `ṁ` lowers `p₁` and raises `p₂`: each `e_k` increases with `ṁ`, so `b(ṁ)` does too (maximum of increasing functions), and the scalar complementarity with bound has a unique solution. The same argument applies to the station with `c` decreasing in `m`, except for machine margins whose monotonicity is only guaranteed in the usual map domain. For multiple organs controlled in a mesh, uniqueness is not proven (two regulators in parallel without inertia are indeterminate: this is the reason for existing inertia and load sharing). **A general proof of uniqueness for a meshed network with multiple controlled organs remains an open research issue**; the code must signal indeterminacy (singular Jacobian named) rather than choosing a solution.

### 3.3 In Newton or outside Newton

The plan required a mode change outside Newton based on model `station_modes.rs`. The inventory shows that the selection of consigne/limits is already solved **in** Newton via `min`/projection, semi-smooth, tested, and that the selection function is **continuous** in current state: there is no law jump at switching, so no hysteresis in solution. Exiting Newton (iterated active set) would be a regression: more solutions, possible cycles. Decision:

| Decision | Location | Reason |
|---|---|---|
| Active consigne or limit, boundary, flow ceiling, closure by complementarity, recycling | in Newton | Continuous selection (`min`, `max`, projection); method `Min` or `FischerBurmeister` (`NcpMethod`) |
| Station shutdown via pressure inversion (suction consignes, flow, speed constraints) | outside Newton | The sign of height is not a local property; discontinuous law |
| Operation, stop, ramp end (`Stopped` ↔ `InService`) | Schedule | Decision dated, not a function of state |
| Detection of a mode change for transient step control | Outside Newton, between trials | Hysteresis of reading, section 4 |

### 3.4 Hysteresis of discrete decisions

Closure on inversion (existing in steady state; extended to transient by work package 3B2, merged; state of the plan in `plan-parite-simone.md` §5): close if `p₁ − p₂ > ε_N·max(p₁, p₂)`; reopen if `p₂ − p₁ > max(ε_N·max(p₁,p₂), 10⁻⁶·p₁)`, where `ε_N` is the solver's relative tolerance. Non-oscillation: between a closure and a reopening, `p₂ − p₁` must cross a band of width at least `10⁻⁶·p₁ > 0`; a sequence of decisions that repeats is detected (already seen set) and signaled as improperly posed; at most 32 switches in steady state, 2 per transient step.

## 4. Transient

### 4.1 Detection of mode change within the step

To each organ we associate the **set of active constraints** `S(x)` read on the solved state, at the existing reading tolerance:

| Mode read | `S` |
|---|---|
| Regulator `Pressure(branche)` | `{branche}` |
| `FlowAtLimit(source)` | `{plafond}` |
| `FlowPressureBoundary(source, branche)` | `{plafond, branche}` |
| `ClosingBoundary(branche)` | `{fermé, branche}` |
| `AutomaticClosed` | `{fermé}` |
| `Pressure(Coincident)` | `{régulation, grand ouvert}` |
| Check valve, blocked, boundary | `{égalité}`, `{débit nul}`, `{égalité, débit nul}` |
| Station | `{active_equation} ∪ {équations de active_limits}` and the mode (`Compression`, `Recycling`, `Stopped`, ...) |

Rule: between two states `x_n` and `x_{n+1}`, there is a mode change if and only if **neither set contains the other** (`S_n ⊄ S_{n+1}` and `S_{n+1} ⊄ S_n`), or if the steady-state mode changes class (on, recycling, off, bypass). Transition from `{régulation}` to `{plafond, régulation}` then to `{plafond}` is a slip across the boundary, without rejection; direct transition from `{régulation}` to `{plafond}` in a step is a change. The boundary plays the role of a hysteresis band of width equal to the reading tolerance `δ`.

Classification of a station outside its operating envelope. A `OutsideEnvelope` station whose selected equation is the bypass equation (`BypassPressure` or `BypassClosed`) stays in the bypass class. A running station outside its envelope keeps its own class, and entering or leaving it still counts. The only bypass margins are the link's flow bounds and the bounds for the chosen direction. These are checks and do not enter any residual. On either side of the bound, the station row (`p_out − p_in` for the open GasLib valve, `min(m, p_out − p_in)` for the native check valve) and its derivatives with respect to the two pressures and the flow are bitwise identical (`station_law.rs`, `a_gaslib_bypass_has_the_same_residual_and_jacobian_on_both_sides_of_its_flow_bound`). The `OutsideEnvelope` verdict is still published in the result. Counting it would cause step rejections based on the sign of a flow whose sign cannot be resolved by shortening the step. In the actual GasLib-4197 all-open case, `compressorStation_6` and `compressorStation_7` are in bypass, in series with two pipes and in parallel with a lossless path (an open valve and a regulator in bypass). Their steady-state flow is zero (published lower bound 0). In the transient, it is only a few 10⁻⁶ kg/s (from −2·10⁻⁵ to +7·10⁻⁶ kg/s around 6 h, on a scale of 98.7 kg/s), spanning the threshold `−δ·échelle = −9,9·10⁻⁷ kg/s`. Before this rule, the class changed from one solved state to the next and every step was rejected. The tests are `transient_mode_hysteresis.rs` and `a_bypass_flow_changing_sign_at_its_link_bound_rejects_no_step` (alternate a flow of ±1 kg/s every 600 s, with 19 rejections before the rule and 0 after).

Non-oscillation: since the selection law is continuous (section 3.3), the state is continuous in time outside declared discontinuities, and each margin `r_k(t)` is Lipschitzian with constant `L` along the solution. A counted switch requires a constraint to go from "active" (`|r_k| ≤ δ`) to "released" (`r_k > δ`) or vice versa by crossing the boundary; two successive counted switches of opposite senses on the same constraint are separated by at least `δ/L`. On `[0, T]`, with `K` constraints, the number of counted switches is at most `K·(1 + L·T/δ)`, finite: no burst of rejections nor collapse of the step. Each counted switch costs at most one rejection, as the Euler restart step is accepted without a new mode test (`step_control.rs`, branch `restart`).

### 4.2 Restart after a mode change

A counted change follows the path `Trial::ModeChange`. The solver rejects the trial, resets the factors, proposes a step divided by `max_step_ratio`, and then applies implicit Euler within allowable step limits. This change alone does not trigger the sequence of Euler steps from the [restart after discontinuity](07-numerics.md#restart-after-discontinuity). This sequence may start on a calendar jump, a flow rate [incompatibility at start or restart](ruptures57.md#calendar-convention-and-restart-procedure), or a station switch outside Newton.

A transition observed between two accepted states remains dated to the resolution of this interval. The [regulator reference case](ruptures57.md#pressure-preserved-at-the-regulator-closure-threshold) shows how a pressure deviation at isolation can persist after closure. Conditional events have distinct localization procedures.

### 4.3 Newton-free closure of a station in transient operation

The suction setpoints, inlet flow rate, and speed are governed by the [pressure inversion rule](04-station-control.md#closure-on-pressure-inversion-in-transient-mode). A converged trial that modifies all stopped stations triggers a search for a shorter interval under the previous rule. The switch results in an Euler restart. The core preserves both accepted timestamps and the logical closure state in `station_switch_intervals`. The width of this interval depends on the calendar, the method, and the allowable lower bound. [Protocol and verification](ruptures57.md#station-closure)

## 5. Station

### 5.1 Envelope

Unchanged: high speed, choking, available power, torque, and piston rate are margins above the minimum setpoint; low speed and pumping are low margins that drive recycling if installed, otherwise yield `OutsideEnvelope` with the named margin.

### 5.2 Quasi-steady-state recycling

Unchanged in law: `0 ≤ q_r ⟂ min(marges basses) ≥ 0`, machine flow rate `m + q_r`, enthalpic mixture at suction after isenthalpic expansion. In transient operation, recycling remains algebraic at each stage: it is quasi-steady-state by construction (no volume or delay in the loop). This is a published assumption, not a hidden limit: a real anti-pumping device has a valve dynamics and a loop volume that this model ignores.

### 5.3 Start and stop by ramp

`ramp_fraction = w ∈ [0, 1]` modulates the setpoint margin (`station/law.rs::setpoint_margin`) with a neutral target of zero height:

| Setpoint | Margin at `w` |
|---|---|
| `OutletPressurePaAbs p*` | `p₁ + w(p* − p₁) − p₂` |
| `PressureRatio ρ*` | `(1 + w(ρ* − 1))·p₁ − p₂` |
| `InletPressurePaAbs p*` | `p₁ − (p₂ + w(p* − p₂))` |
| `InletMassFlowKgS q*` | `w·q* − m` |
| `SpeedPerS` | rejected if `w` is declared (error named: no zero-speed map) |

At `w = 1`, the existing margins are recovered bit for bit. At `w = 0`, the target produces no head. With `p₂ ≥ p₁`, the margin is negative and complementarity closes the station at zero flow without a singularity. A **startup** lasting `T` at `t₀` is specified by knot `Hold` at `t₀` from `Stopped` to `InService` with `w = 0` (a jump with no hydraulic effect and zero flow on either side), followed by knot `Linear` at `t₀ + T` with `w = 1`. The station opens on its own when the target exceeds the downstream pressure. A **shutdown** uses the reverse ramp, followed by a knot from `Hold` to `Stopped` at `t₀ + T`. If the station is already closed by the control law, this jump has no effect. The schedule interpolates `w` (`schedule.rs::blend`, missing value ≡ 1). Turbine acceleration and startup time are outside the scope of this model.

### 5.4 Combustible gas

The [reference case C9](../../../back/crates/gazflow-core/tests/transient_station.rs) controls the suction withdrawal, the flow rate difference between the two ports, and the cumulative balance at each time step of a steady-state maintenance of 3 600. Simultaneous variations in load, fuel, and operating modes require additional verification.

## 6. Example cases and expected values

Common assumptions: ideal gas `R_s = 500 J/(kg·K)`, `c_p = 1750 J/(kg·K)` (`IdealGas::with_specific_gas_constant(1750.0, 500.0)`), thus `κ = 1,4` and `e = (κ−1)/κ = 2/7`; `T = 300 K`, `χ = R_s T = 1,5·10⁵ m²/s²`; constant friction `λ = 0,02` (`PipeFriction::Constant(0.02)`); horizontal pipes; `convective_term = false`. Pipe `L = 10 km`, `D = 0,5 m`: with constant friction and `χ`, the mesh law is exactly composed ([pipes](02-pipe.md)), and

```text
p_amont² − p_aval² = K ṁ²,   K = χ λ L / (D A²) = 1,556 293 381·10⁹ Pa²/(kg/s)²
```

The values below are calculated using this formula (independent calculation to be redone in the test, no constant copied without the formula).

### C1. Regulator: flow setpoint followed by minimum upstream limit (new)

Node `s` at imposed pressure `p_s`, pipe `s → a`, regulator `a → b` with `flow_setpoint_kg_s = 50` and `min_inlet_pressure_pa_abs = 50 bar`, `b` set to 30 bar, no terminal loss.

| `p_s` | Mode | `ṁ` (kg/s) | `p_a` (Pa) |
|---|---|---|---|
| 60 bar | Flow upper limit (`FlowAtLimit(Setpoint)`) | 50 | √(p_s² − K·50²) = 5 666 503.909 |
| 52 bar | Upstream limit (`Pressure(InletMinimum)`) | √((p_s² − p_min²)/K) = 36.205 066 | 5 000 000 |
| Switching | Boundary | 50 | 5 000 000 at `p_s* = √(p_min² + K·50²) = 5 375 010,089 Pa` |

Steady-state case tolerances C1 to C3 (`regulator_limits.rs`): flow rate up to `10⁻⁹` kg/s at the ceiling, `10⁻⁸` in relative when a pressure condition occurs (pressure branch, switching point); pressure at 1 Pa. Measured flow deviation: 3.4·10⁻⁹ kg/s on 50 kg in absolute (7·10⁻¹¹ in relative). The transient maintained points (C5 to 7 200 s: 2·10⁻¹² in relative; C6: 8·10⁻¹⁰) follow the same tolerance of `10⁻⁸`.

### C2. Regulator: setpoint flow rate followed by downstream maximum limit (new field; behavior already achievable today with a pressure setpoint).

`a` set to 60 bar, regulator `a → b` with `flow_setpoint_kg_s = 50` and `max_outlet_pressure_pa_abs = 45 bar`, pipe `b → c`, `c` imposed.

| `p_c` | Mode | `ṁ` | `p_b` |
|---|---|---|---|
| 40 bar | Flow rate upper limit | 50 | √(p_c² + K·50²) = 4 459 902.852 |
| 43 bar | Downstream limit (`Pressure(OutletMaximum)`) | √((p_max² − p_c²)/K) = 33.628 740 | 4 500 000 |
| Switching | Boundary | 50 | at `p_c* = 4 044 659,015 Pa` |

Non-regression check: C2 with `pressure_setpoint_pa_abs = 45 bar` instead of the limit yields the same `ṁ` and `p_b` (mode `Pressure(Regulating)`).

### C3. Regulator: upstream setpoint only (new).

Assembly C1 without flow rate upper limit, `inlet_pressure_setpoint_pa_abs = 55 bar`, `p_s = 60 bar`: `p_a = 55 bar`, `ṁ = √((60² − 55²)·10¹⁰/K) = 60,783 848` kg/s. With `p_s = 54 bar`: `p_a ≥ p_s > p_cons` impossible at positive flow, closed (`AutomaticClosed`), `ṁ = 0`, `p_a = 54 bar`.

### C4. Station: setpoint flow rate followed by maximum pumping (existing in steady state, to be proven).

`a` set to 30 bar, station `a → b`, piston `operating_volume_m3 = 0,5`, speeds `[0,5 ; 8]` tr/s, `adiabatic_efficiency = 0,8`, electric motor with capacity ≥ 5 MW, `electric_efficiency = 1`, `outlet_max_pressure_pa_abs = 45 bar`, setpoint `InletMassFlowKgS 40`, pipe `b → c`, `c` imposed. At suction `ρ₁ = 20 kg/m³`, `ṁ = 20·0,5·n`.

| `p_c` | Mode, equation | `ṁ` | `p_b` | Speed | Power |
|---|---|---|---|---|---|
| 40 bar | `Compression`, `Setpoint` | 40 | 4 300 008.071 | 4.0 tr/s | `ṁH/η` = 2 843 781 W |
| 43.5 bar | `Compression`, `MaximumOutletPressure` | 29.205 963 | 4 500 000 | 2.920 6 tr/s | 2 354 101 W |
| Switching | Boundary | 40 | 4 500 000 at `p_c* = 4 214 253,266 Pa` | | |

With `H = χ (r^e − 1)/e`, `r = p_b/p_a`.

### C5. Transient: forward and backward without oscillation (common acceptance of the step).

**Reading current tests.** The [regulator C5](../../../back/crates/gazflow-core/tests/transient_mode_hysteresis.rs) replays assembly C2, with downstream setpoint of 45 bar and flow upper limit of 50 kg/s. The [assembly C1 with upstream limit](../validation/transient/b14/regularite.md) has its own adaptive domain. The [station C4](../../../back/crates/gazflow-core/tests/transient_station.rs) retains the historical upper limit of four isothermal storage releases. The separate test with thermal relaxation observes eight. The design values below are read with these distinctions.

C1 and C4 replayed in transient mode, with pressure set as follows: held constant until 0, linear ramp to the second steady-state value at 3 600 s, held constant until 7 200 s, ramp back to 10 800 s, held constant until 14 400 s. The acoustic time of the pipe is `L/√χ ≈ 26 s` and the friction relaxation time is on the order of 10² s: after 3 000 s of holding, the state reaches steady state.

- At 7 200 s and 14 400 s: values from tables C1 and C4, flow rate at `10⁻⁴` in relative terms, pressures at 50 Pa.
- Sequence of operating modes read from accepted samples: exactly two mode changes counted (upward, downward), in this order.
- Adaptive rejections: four for the regulator at 500 m and four for the station at 250 m, with both mode changes and threshold values from the tolerance sheets. The imposed time step of 60 s retains four rejections and zero step reduction for each case. [Regulator C5 Diagnosis](../validation/transient/b02-c5-pressure-slope.md) · [Station C4 Diagnosis](../validation/transient/b03-c4-station-restart.md)
- Mass balance cumulative: criterion from existing transient test cases (`cumulative_balance_error_kg`, `linepack_relative_imbalance`, see `transient_network.rs`), repeated without relaxation.

The switching time is not tested against the quasi-steady value (the pipe inventory shifts it by several hundred seconds): it must only fall within the corresponding ramp period.

### C6. Transient: holding at the boundary

C1 with `p_s` maintained at `p_s* = 5 375 010,089 Pa` during 7 200 s, since the steady state at this pressure. Expected: at most 1 rejection of `ModeChange`, number of steps accepted at most 1.1 times that of the same setup at `p_s = 60 bar` (regulator truly at ceiling), flow rate at 50 kg/s at `10⁻⁶` in relative terms. Without the section rule 4.1, this case may reject repeated steps: it serves as a regression test for hysteresis.

### C7. Network-level recycling

`a` imposed at 30 bar, station `a → b` piston `operating_volume_m3 = 0,1`, speeds `[1 ; 8]` tr/s, `recycle_installed = true`, setpoint `OutletPressurePaAbs p* = 30·1,1^3,5 bar = 4 187 893,731 Pa`, short pipe `b → c` (1 km, `D = 0,5 m`), suction `q` at `c`. `ρ₁ = 20 kg/m³`, minimum machine flow rate `20·0,1·1 = 2 kg/s`, `H = χ·0,1/e = 52 500 J/kg`.

| `q` | Mode | net | recycling | machine flow rate | Power |
|---|---|---|---|---|---|
| 3 kg/s | `Compression` | 3 | 0 | 3 | 196 875 W |
| 1 kg/s | `Recycling` | 1 | 1 | 2 | 131 250 W |

In transient mode, ramp of `q` from 3 to 1 then from 1 to 3 kg/s: at each sample, algebraic identity `q_r = max(0, 2 − m_net)` to `10⁻⁶` kg/s and power `(m_net + q_r)·H/0,8` to `10⁻⁶` in relative terms.

### C8. Ramp-based operation

`a` set to 30 bar, station `a → b` (piston `0,5 m³`, velocities `[0,5 ; 8]`, recycling installed), setpoint `OutletPressurePaAbs 40 bar`, pipe `b → c` from C1, `c` set to 35 bar. Initial state: `Stopped`, `p_b = 35 bar`, zero flow. Start at `t₀ = 600 s`, `T = 600 s`. While the station is closed, `p_b = 35 bar` exactly (zero flow in `b → c`), so opening occurs at `w* = (35 − 30)/(40 − 30) = 0,5`, i.e., at `t* = 900 s`.

- One time step before `t*`: zero flow at station, mode `Stopped`.
- One time step after `t*`: positive flow.
- At 7 200 s: `p_b = 40 bar` at 50 Pa, `ṁ = √((40² − 35²)·10¹⁰/K) = 49,087 385` kg/s at `10⁻⁴` relative.
- Symmetric shutdown from 7 200 to 7 800 s: closure by law at `w = 0,5` with downstream pressure held, zero flow at 7 800 s, jump to `Stopped` without rejection.
- Rejections with a prescribed 60 s step and 250 m cells (measured, `c8_the_station_starts_by_ramp_at_900_s_and_closes_at_7500_s`). Of 11 rejected steps in total, 3 required Newton step reductions (at 7 440 s, then twice at 7 470 s). Closure causes Newton step reductions at the bend in the closure curve where delivered flow reaches zero. The other 8 rejections arise from mode changes, with 1 at startup (between 600 s and 1 200 s), none from 1 200 s to 7 200 s and 7 in the closure window. The absence of rejections therefore applies only from 1 200 s to 7 200 s and to the final jump to `Stopped`. The test allows at most 3 step reductions and 8 mode rejections.

### C9. Fuel in transient operation

C4 at 40 bar with a gas turbine (consumption measurements of `steady_l5c.rs::station_fuel_uses_the_local_suction_or_external_recipe_without_an_override`), suction sampling. Maintained for 3 600 s since steady state: at each sample, `m_in − m_out = fuel_kg_s` at `10⁻⁹` kg/s, `fuel_kg_s` equal to the steady-state value at `10⁻⁶` relative, cumulative balance within existing tolerance.

### C10. Closure outside Newton in transient operation

The [transient benchmark](../../../back/crates/gazflow-core/tests/transient_station_closure.rs) imposes 30 bar at `a` and a suction flow setpoint of 40 kg/s for station `a → b`. A 10 km pipe connects `b` to `c`. The pressure imposed at `c` decreases from 35 to 20 bar over 3 600 s, then returns to 35 bar over another 3 600 s. The station enters `Stopped` with `active_equation = BelowSuction`, then reopens. Two switches are expected, and no step in operation shall exhibit inversion beyond the Newton tolerance. The [resolution check](ruptures57.md#station-closure) maintains the same ceiling of 60 s for two minimum step sizes.

## 7. What the model does not do

- Controller dynamics: switching is instantaneous; no PI time constant, no regulation overshoot.
- Anti-pumping dynamics, machine inertia, startup time: out of bounds; recycling is quasi-steady state.
- Mode switches are observed at the resolution of accepted steps. A pressure inversion may cause a step shortening. The [conditional events](07-numerics.md#conditional-events-step-4b) have their own temporal tolerance criterion.
- Uniqueness guaranteed in a mesh with multiple controlled components: not proven (section 3.2).
