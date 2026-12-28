> English translation. [Archived v1 source](capacity-constraints-plan.md) preserved verbatim.

# Implementation plan - Entry and exit capacities

> Core archive 0.2.x. The behaviors and results described correspond to this version.

> Extension of the GazFlow solver to incorporate capacity constraints (minimum/maximum flow) at inlet/outlet nodes, using an iterative projection solver with a barrier.

## Overview

### Current problem

The solver takes **fixed flows** at each node and computes the resulting pressures. If a scenario violates the physical or contractual capacity limits of an inlet/outlet node, the user is not informed.

### Objective

Integrate the capacity bounds $Q_i^{\min} \leq d_i \leq Q_i^{\max}$ into the model, with two modes:

1. **Verification**: solve normally, then diagnose violations.
2. **Optimization**: automatically adjust flow rates to respect the bounds while remaining as close as possible to the requested scenario.

### Fundamental distinction: slack nodes versus free nodes

Capacity bounds apply differently depending on node type:

| Node type | Pressure | Flow rate | Capacity bounds | Role in optimization |
|---|---|---|---|---|
| **Slack** (sources, `pressure_fixed_bar` defined) | Fixed (input) | Calculated by the solver (output) = pipe balance | The flow rate is a consequence of network pressures and demands | Verification + **implicit constraint** in optimization |
| **Free** (sinks, inner nodes without fixed pressure) | Calculated (output) | Fixed as demand (input) | The flow rate is directly controllable | Check + optimization variable |

### Why coupling through slack nodes complicates optimization

At first glance, optimizing demands at free nodes seems straightforward. Each $d_i$ would simply be clamped to $[d_i^{\min}, d_i^{\max}]$. The **coupling through the slack nodes** makes the problem nontrivial.

**Example.** A Y-shaped network has 1 source (slack, maximum capacity 120 m³/s) and 2 sinks.
- Sink A has target = −80, bounds = [−100, 0]
- Sink B has target = −70, bounds = [−100, 0]

The naive clamping yields $d_A = -80$, $d_B = -70$, total = 150 m³/s. The source must supply 150, but its maximum capacity is 120. **The slack node exceeds its capacity.**

Meeting all bounds, including those at the slack node, requires **coordinated reductions in adjustable demands**. This is an optimization problem with coupled constraints.

### Mathematical formulation

$$ \min_{\mathbf{d}_{\text{free}}} \quad \sum_{i \in \mathcal{B}_{\text{free}}} w_i \cdot (d_i - d_i^{\text{cible}})^2 $$

$$ \text{subject to} \quad d_i^{\min} \leq d_i \leq d_i^{\max} \quad \forall i \in \mathcal{B}_{\text{free}} \quad \text{(free-node bounds)} $$

$$ d_j^{\min} \leq d_j^{\text{eff}}(\mathbf{d}_{\text{free}}) \leq d_j^{\max} \quad \forall j \in \mathcal{B}_{\text{slack}} \quad \text{(implicit slack-node bounds)} $$

where $d_j^{\text{eff}}(\mathbf{d}_{\text{free}}) = -\sum_k Q_{jk}(\boldsymbol{\pi}(\mathbf{d}_{\text{free}}))$ is the actual flow at slack node $j$, a nonlinear function of the free demands via the hydraulic solution $\boldsymbol{\pi}$.

**Note on the objective function:** The weights $w_i$ are by default uniform ($w_i = 1$). The solver architecture allows for other options (priority weights, economic cost) without altering the algorithm.

### Method selected: iterative projection

The initial approach (Schur complement on the KKT system) is mathematically elegant but:
- Correct derivation does NOT yield a simple diagonal modification of the Jacobian (the reduced system is $J^T \Sigma J$, not $J - \text{diag}$).
- Implementation is invasive and difficult to validate.

The selected approach is an **iterative projection method**:

```
d = clamp(d_cible, d_min + ε, d_max - ε)          [free-node bounds]

for outer_iter = 1..max_outer:
  Step 1 - Solve the physical model
    π = solve_newton(network, d)                    [existing solver, UNCHANGED]

  Step 2 - Compute effective flows at slack nodes
    d_slack_eff[j] = -Σ Q_jk(π)  for each slack node j

  Step 3 - Check slack bounds
    slack_ok = are all slack bounds satisfied?
    if slack_ok AND |d - d_old| < tol: CONVERGED

  Step 4 - Update free demands
    for each bounded free node i:
      d[i] = projet_proximal(d[i], d_cible[i], d_slack_eff, bounds, outer_iter)

  Warm start with π as the initial pressures for the next iteration
```

Step 4 (proximal projection) is at the core of the algorithm. Two strategies:

**Strategy A - Proportional reduction (simple, robust).** If total demand exceeds total slack capacity, reduce demands proportionally to their deviation from the target: $$ d_i^{\text{new}} = d_i^{\text{cible}} \cdot \frac{C_{\text{slack}}}{\sum |d_j^{\text{cible}}|} $$ then re-clamp within free bounds. Converges in 2–3 iterations.

**Strategy B - Proximal barrier (optimal, slower).** Solve a 1D subproblem at each node using a logarithmic barrier, introducing a penalty term for slack violation. Converges to optimality in ~5–8 iterations.

**Implementation starts with strategy A** because it is simpler and sufficient for the MVP. The code structure allows strategy B to be added later.

### Convergence

The convergence of the alternating method is **not formally guaranteed** by standard theorems (Bertsekas, 1999) because:
- The problem is not block-separable (the slack flow depends on free demands via $\pi$).
- The mapping $\mathbf{d} \to \mathbf{d}^{\text{new}}$ is not proven to be contractive in general.

**In practice**, convergence is observed because:
1. The gas network exhibits regular behavior ($\pi(d)$ is locally Lipschitz, monotone in $d$).
2. The proportional reduction (strategy A) is a contraction with factor $< 1$ when the excess demand is uniform.
3. Warm-starting pressures accelerates internal convergence.

The solver implements a **safeguard**. If the residual d fails to decrease for 3 consecutive iterations, the solver stops and returns an infeasibility diagnostic.

### Infeasibility management

If capacity bounds are incompatible with physics (e.g., minimum total demand > total source capacity):
1. Detect objective stagnation after 3 iterations without progress.
2. Return the best point found with an `InfeasibilityDiagnostic`:
   - Which constraint (slack or free) is violated.
   - By how much (negative margin).
   - Suggestion: which nodes to adjust.

### References

- Wächter & Biegler (2006). Interior-point filter line-search for large-scale NLP. *Math. Prog.*, 106(1).
- Nocedal & Wright (2006). *Numerical Optimization*, 2nd ed. Springer. Chap. 17–19.
- Koch et al. (2015). *Evaluating Gas Network Capacities*. SIAM MOS.
- Pfetsch et al. (2015). Validation of Nominations in Gas Network Optimization. *ZIB-Report 12-41*.
- Ríos-Mercado & Borraz-Sánchez (2015). Optimization in gas transport. *Applied Energy*, 147.

---

## Phase dependencies

| Phase | Objective | Dependencies |
|-------|----------|-------------|
| **P0** | Data model + parser | None |
| **P1** | Post-simulation verification | P0 |
| **P2** | Interior-point solver | P0 |
| **P3** | API integration + WebSocket | P1, P2 |
| **P4** | Frontend | P3 |
| **P5** | Integration tests + validation | P4 |

---

## Phase 0 - Data model and parser

### Objective

Enrich `Node` with flow rate bounds and parse GasLib capacities.

### Tasks

| # | Task | Files | Input | Output | Tests |
|---|-------|----------|--------|--------|-------|
| **P0-1** | Add `flow_min_m3s: Option<f64>` and `flow_max_m3s: Option<f64>` to `Node` | `back/src/graph/mod.rs` | - | Compilation OK, JSON serialization includes new fields | `cargo check` |
| **P0-2** | Parse `<flowMin>` and `<flowMax>` tags from GasLib `.net` nodes | `back/src/gaslib/parser.rs` | GasLib-11/24/582 `.net` files | `flow_min_m3s` / `flow_max_m3s` filled when present in XML | T0-1 |
| **P0-3** | Create `CapacityBounds` struct | `back/src/solver/capacity.rs` (new) | `GasNetwork` + `demands` | `HashMap<usize, (f64, f64)>` of bounded nodes | T0-2 |
| **P0-4** | Update insta snapshots | `back/src/gaslib/snapshots/` | - | Snapshots updated with new fields | `cargo test` insta |

#### Tests for phase 0

| ID | Test | Type | Description |
|----|------|------|-------------|
| T0-1 | `test_parser_reads_flow_capacity_bounds` | Unit | Checks that the parser extracts `flow_min_m3s` / `flow_max_m3s` from source/sink nodes in GasLib-11 |
| T0-2 | `test_capacity_bounds_from_network` | Unit | Builds a `CapacityBounds` from a 2-node network with bounds, verifies values |

#### Technical details - P0-2

GasLib XML contains `<flowMin>` and `<flowMax>` on **all node types** (source, sink, innode):

```xml
<source id="entry01">  <!-- flowMin=50, flowMax=750 (positive, injection) -->
  <flowMin value="50.0" unit="1000m_cube_per_hour"/>
  <flowMax value="750.0" unit="1000m_cube_per_hour"/>
</source>

<sink id="exit01">    <!-- flowMin=50, flowMax=1250 (positive values = withdrawal MAGNITUDES) -->
  <flowMin value="50.0" unit="1000m_cube_per_hour"/>
  <flowMax value="1250.0" unit="1000m_cube_per_hour"/>
</sink>
```

**⚠️ GasLib and code sign conventions**

In GasLib, sink bounds are **positive magnitudes** (amount withdrawn). In the code, withdrawals are **negative** ($d < 0$). The parser must perform the conversion:

| GasLib node type | `flowMin` GasLib | `flowMax` GasLib | `flow_min_m3s` code | `flow_max_m3s` code |
|---|---|---|---|---|
| `source` (entry) | 50 | 750 | +50 × conv | +750 × conv |
| `sink` (exit) | 50 | 1250 | **−1250** × conv | **−50** × conv |
| `innode` | −1100 | 1100 | −1100 × conv | +1100 × conv |

where $\text{conv} = 1000/3600$ for unit `1000m_cube_per_hour` → m³/s.

**Rule:** for `sink`, invert and swap: `flow_min_code = -flowMax_gaslib`, `flow_max_code = -flowMin_gaslib`. For `source` and `innode`, map directly.

The parser must:
1. Add `flow_min` and `flow_max` to `XmlNode` (same pattern as `pressure_min` / `pressure_max`).
2. Detect the node type (`source` / `sink` / `innode`) - already parsed by `XmlConnection` variant, but the node type itself must be propagated (add a field `node_type: NodeType` or use a heuristic based on the name/context).
3. Convert units to m³/s (re-use the logic from `scenario.rs`).
4. Apply the sign rule for sinks.
5. Map to `Node.flow_min_m3s` / `Node.flow_max_m3s` in `load_network`.

Validation on GasLib-11: `entry01` (source) → `[+13.89, +208.33]` m³/s; `exit01` (sink) → `[-347.22, -13.89]` m³/s; innodes → no useful bounds (±305 m³/s, quasi-free).

---

## Phase 1 - Post-simulation verification

### Objective

After convergence of the existing solver, check capacity bounds and produce a diagnostic.

### Compute effective flow rate per node

The `SolverResult` contains flow rates by **pipe**, not by node. To verify bounds, the net flow must be calculated at each node:

- **Free nodes** (non-slack): the effective flow rate = `d_i` (the supplied demand). If the solver has converged, it is also `−Σ Q_ij` (pipe balance). The check is trivial.
- **Slack nodes** (pressure fixed): the effective flow rate is computed by pipe balance: `d_i^eff = −Σ Q_ij(i)`. This is the quantity to compare against the bounds.

The function `validate_solution_physics` in `steady_state.rs` already computes this balance (`node_balance`). Reuse this logic.

### Tasks

| # | Task | Files | Input | Output | Tests |
|---|-------|----------|--------|--------|-------|
| **P1-1** | Create `CapacityViolation` struct | `back/src/solver/capacity.rs` | - | `{ node_id, bound_type: Min\|Max, limit, actual, margin }` | - |
| **P1-2** | Implement `compute_node_effective_flows()` | `back/src/solver/capacity.rs` | `GasNetwork` + `SolverResult` + `demands` | `HashMap<String, f64>` : effective flow rate per node | T1-1 |
| **P1-3** | Implement `check_capacity_violations()` | `back/src/solver/capacity.rs` | Effective flows + `CapacityBounds` | `Vec<CapacityViolation>` | T1-2, T1-3 |
| **P1-4** | Implement `check_pipe_flow_violations()` | `back/src/solver/capacity.rs` | `GasNetwork` + `SolverResult` | `Vec<CapacityViolation>` for pipes whose flow falls outside `flowMin`/`flowMax` | T1-5 |
| **P1-5** | Add `capacity_violations: Vec<CapacityViolation>` to `SolverResult` | `back/src/solver/steady_state.rs` | - | Optional field, `#[serde(default, skip_serializing_if = "Vec::is_empty")]` | T1-6 |

**Note:** GasLib also provides bounds `<flowMin>`/`<flowMax>` on the **pipes** (connections). They are already parsed in `XmlConnectionRaw` (used for valve open/closed detection). Reuse them to simplify verification. Pipes have symmetric bounds (e.g., ±1100 1000m³/h) and signed flows (negative = reverse flow).

#### Tests for phase 1

| ID | Test | Type | Description |
|----|------|------|-------------|
| T1-1 | `test_effective_flows_match_demands_for_free_nodes` | Unit | Net pipe flow = demand at free nodes after convergence |
| T1-2 | `test_no_violation_when_within_bounds` | Unit | Scenario within bounds → `violations.is_empty()` |
| T1-3 | `test_detects_overflow_violation` | Unit | Node flow > max → violation detected with correct values |
| T1-4 | `test_detects_underflow_violation` | Unit | Node flow < min → violation detected (important for sinks with minimum withdrawal) |
| T1-5 | `test_pipe_flow_violation_detected` | Unit | Pipe flow > max → pipe violation detected |
| T1-6 | `test_solver_result_includes_violations` | Unit | `SolverResult` serialized in JSON contains the field when non-empty, absent when empty |

---

## Phase 2 - Constraint solver (iterative projection with barrier)

### Objective

Implement the core of the constraint solver: outer loop alternating between a Newton solve (existing solver, unchanged) and demand updates via barrier projection.

### Architecture

```
solver/
├── mod.rs              ← add `pub mod capacity;`
├── capacity.rs         ← NEW - CapacityBounds, verification, constrained solver
├── newton.rs           ← UNCHANGED
├── steady_state.rs     ← UNCHANGED (public functions)
├── gas_properties.rs   ← UNCHANGED
└── iterative.rs        ← UNCHANGED
```

**Note:** Unlike the first version of the plan, `newton.rs` is NOT modified. The constraint solver calls `solve_steady_state_with_progress` as a black box.

### Tasks

| # | Task | Files | Input | Output | Tests |
|---|-------|----------|--------|--------|-------|
| **P2-1** | Implement `ConstrainedSolverConfig` and `ConstrainedSolverResult` | `back/src/solver/capacity.rs` | - | Configuration structs (max_outer, relax_factor, strategy) and enriched result (`active_bounds`, `adjusted_demands`, `objective_value`, `outer_iterations`, `slack_violations`) | T2-1 |
| **P2-2** | Implement `clamp_initial_demands()` | `back/src/solver/capacity.rs` | `target_demands`, `capacity_bounds` | Initial demands clamped in `[d_min + ε, d_max - ε]` | T2-2 |
| **P2-3** | Implement `compute_slack_effective_flows()` | `back/src/solver/capacity.rs` | `GasNetwork`, `SolverResult` | `HashMap<String, f64>`: effective flow rates at slack nodes only | T2-3 |
| **P2-4** | Implement `proportional_demand_reduction()` (strategy A) | `back/src/solver/capacity.rs` | Current demands, free-node bounds, effective slack flows, slack bounds | New demands reduced proportionally to satisfy slack bounds | T2-4 |
| **P2-5** | Implement the outer loop | `back/src/solver/capacity.rs` | Config + network + all bounds + demands | Loop from clamp → Newton solve → check slack → adjust demands → repeat | T2-5 |
| **P2-6** | Implement infeasibility detection and stagnation guard | `back/src/solver/capacity.rs` | Objective history + max_outer_iter | `InfeasibilityDiagnostic` if non-convergence or stagnation (3 iterations without progress) | T2-6 |
| **P2-7** | Expose `solve_steady_state_constrained` + progress callbacks | `back/src/solver/capacity.rs`, `back/src/solver/mod.rs` | Complete public signature | Callable function from API, progress report with `outer_iter` + `inner_iter` | T2-7 |

#### Mathematical details - Strategy A (proportional reduction)

After convergence of the internal Newton solver, effective slack flows are computed. If a slack $j$ violates its upper bound:

$$ \text{excess}_j = d_j^{\text{eff}} - d_j^{\max} $$

The total excess is distributed among free demands in proportion to their magnitudes:

$$ d_i^{\text{new}} = d_i - \alpha \cdot \frac{|d_i|}{\sum_k |d_k|} \cdot \text{total excess} $$

then clamped again to the free-node bounds. The factor $\alpha \in (0, 1]$ (under-relaxation, default 0.95) prevents oscillations. The same logic applies to lower-bound violations.

This strategy is:
- **Correct**: monotonically reduces excess flow (by construction).
- **Non-optimal**: does not formally minimize $(d - d_{\text{cible}})^2$. However, the proportional reduction is a reasonable heuristic that treats nodes equally.
- **Rapid**: converges in 2–4 iterations in typical cases.

#### Limit case: $d_{\min} = d_{\max}$ (fixed flow)

If a node has $d_{\min} = d_{\max}$ (fixed capacity), the clamp imposes $d = d_{\min}$ with no degree of freedom. This node is excluded from proportional reduction. Insufficient margin at fixed-flow nodes → infeasible problem.

#### Technical details - P2-5

```
d_free = clamp_initial_demands(d_target, free_bounds)

for outer_iter = 1..max_outer:
  result = solve_newton(network, d_free, warm_start_π)
  if Newton fails to converge: exit with diagnostic

  d_slack_eff = compute_slack_effective_flows(network, result)
  slack_violations = check_slack_bounds(d_slack_eff, slack_bounds)

  if slack_violations.is_empty():
    CONVERGED - return result + adjusted_demands + check(free bounds)

  d_old = d_free.clone()
  d_free = proportional_demand_reduction(d_free, free_bounds, slack_violations)

  Δd_max = max |d_free[i] - d_old[i]|
  if Δd_max < tol: STAGNATION - return best result + infeasibility diagnostic

  warm_start_π = result.pressures  [warm start to speed up the next Newton solve]
```

#### Target signature - P2-7

```rust
pub fn solve_steady_state_constrained<F>(
    network: &GasNetwork,
    target_demands: &HashMap<String, f64>,
    capacity_bounds: &CapacityBounds,
    initial_pressures_bar: Option<&HashMap<String, f64>>,
    config: ConstrainedSolverConfig,
    on_progress: F,
) -> Result<ConstrainedSolverResult>
where
    F: FnMut(ConstrainedProgress) -> SolverControl;
```

```rust
pub struct ConstrainedProgress {
    pub outer_iter: usize,
    pub inner_progress: SolverProgress,  // from the underlying Newton solver
    pub objective: f64,
    pub demand_delta_max: f64,
    pub mu: f64,
}
```

#### Tests for phase 2

| ID | Test | Type | Description |
|----|------|------|-------------|
| T2-1 | `test_constrained_config_defaults` | Unit | Default configuration is valid |
| T2-2 | `test_clamp_initial_demands_respects_bounds` | Unit | Clamped demands in `]d_min, d_max[` |
| T2-3 | `test_slack_effective_flows_match_balance` | Unit | `compute_slack_effective_flows` is consistent with mass balance |
| T2-4 | `test_proportional_reduction_reduces_total` | Unit | Proportional reduction decreases total demand |
| T2-5 | `test_proportional_reduction_respects_free_bounds` | Unit | After reduction, all free demands remain within their bounds |
| T2-6 | `test_constrained_no_iteration_when_all_bounds_ok` | Integration | Wide bounds, no slack violation → converges in 1 outer iteration |
| T2-7 | `test_constrained_reduces_demand_on_slack_violation` | Integration | Y-network, bounded source, total demand too high → reduced demands |
| T2-8 | `test_constrained_fixed_demand_node_excluded` | Integration | Node with d_min = d_max excluded from reduction |
| T2-9 | `test_constrained_vs_unconstrained_gaslib11` | Integration | GasLib-11, native GasLib bounds (wide) → results nearly identical |
| T2-10 | `test_constrained_gaslib11_tight_slack_bound` | Integration | GasLib-11, tighter source bound → demands adjusted, slack bounds satisfied |
| T2-11 | `test_constrained_infeasible_returns_diagnostic` | Integration | Impossible bounds → `InfeasibilityDiagnostic` returned |

---

## Phase 3 - API and WebSocket integration

### Objective

Expose capacities and the constrained solver via the REST API and WebSocket.

### Tasks

| # | Task | Files | Input | Output | Tests |
|---|-------|----------|--------|--------|-------|
| **P3-1** | Enrich `NodeDto` and `GET /api/network` with the bounds | `back/src/api/mod.rs` | `Node.flow_min_m3s/flow_max_m3s` | JSON `nodes[].flow_min_m3s`, `flow_max_m3s` (nullable) | T3-1 |
| **P3-2** | Create struct `CapacityBoundDto { min: f64, max: f64 }` for the API (no tuple) | `back/src/api/mod.rs` | - | Struct serializable/deserializable in JSON `{ "min": 0.0, "max": 5.0 }` | - |
| **P3-3** | Add optional `capacity_bounds` to `SimulateRequest` | `back/src/api/mod.rs` | - | `Option<HashMap<String, CapacityBoundDto>>` | T3-2 |
| **P3-4** | Add `capacity_bounds` and `mode` to `ClientMessage::StartSimulation` | `back/src/api/ws.rs` | - | `mode: Option<"check"\|"optimize">`, `capacity_bounds: Option<…>` | T3-3 |
| **P3-5** | Select the constrained solver or the standard solver with checks by mode | `back/src/api/mod.rs`, `back/src/api/ws.rs` | Presence of `mode`/`capacity_bounds` | Check → standard solve and violations, Optimize → constrained solver | T3-4 |
| **P3-6** | Enrich WS `converged` messages with `capacity_violations`, `active_bounds`, `adjusted_demands` | `back/src/api/ws.rs` | `ConstrainedSolverResult` | Optional new JSON fields in the message | T3-5 |
| **P3-7** | Adapt the export module for constrained results | `back/src/api/export.rs` | `ConstrainedSolverResult` | Export JSON/CSV/ZIP includes violations and adjusted demands | T3-6 |

**API Note:** Do not use `HashMap<String, (f64, f64)>` for bounds - `serde` does not serialize tuples in a readable JSON format. Use a struct `CapacityBoundDto { min: f64, max: f64 }`.

#### Tests for phase 3

| ID | Test | Type | Description |
|----|------|------|-------------|
| T3-1 | `test_api_network_includes_capacity_bounds` | API | `GET /api/network` returns `flow_min_m3s` and `flow_max_m3s` for nodes |
| T3-2 | `test_api_simulate_with_capacity_bounds` | API | `POST /api/simulate` with bounds → constrained result |
| T3-3 | `test_ws_start_with_capacity_bounds_and_mode` | WS | `start_simulation` message with `mode` and `capacity_bounds` → starts simulation |
| T3-4 | `test_ws_check_mode_returns_violations_only` | WS | `check` mode → standard solve and violation reporting without optimization |
| T3-5 | `test_ws_constrained_converged_includes_violations` | WS | In `optimize` mode → the `converged` message contains `capacity_violations`, `active_bounds`, `adjusted_demands` |
| T3-6 | `test_export_includes_constrained_fields` | API | JSON export of a constrained result includes adjusted demands |
| T3-7 | `test_api_simulate_without_bounds_unchanged` | API | `POST /api/simulate` without bounds or mode → unchanged behavior |

---

## Phase 4 - Frontend

### Objective

Display capacities in the UI, allow configuration of the mode (verification / optimization), and visualize constrained results.

### Tasks

| # | Task | Files | Input | Output | Tests |
|---|-------|----------|--------|--------|-------|
| **P4-1** | Enrich `NodeDto` with `flow_min_m3s`, `flow_max_m3s` | `front/src/stores/network.ts` | API response | Fields available in the store | T4-1 |
| **P4-2** | Create TypeScript types `CapacityBound`, `CapacityViolation`, `ConstrainedResult` | `front/src/services/api.ts`, `front/src/services/ws.ts` | - | TypeScript interfaces for the new API/WS fields | T4-2 |
| **P4-3** | Restrict `DemandControls` sliders to capacity bounds | `front/src/components/DemandControls.vue` | `node.flow_min_m3s`, `node.flow_max_m3s` | Slider attributes `:min` and `:max` reflect the bounds (conversion m³/s → display) | - |
| **P4-4** | Add mode selector (Verify / Optimize / Free) | `front/src/components/SimulationPanel.vue` | - | `q-btn-toggle` sending `mode` during simulation | - |
| **P4-5** | Enrich `WsServerMessage` with `capacity_violations`, `active_bounds`, `adjusted_demands` | `front/src/services/ws.ts` | Server message | Updated types, parsing in `handleWsMessage` | T4-3 |
| **P4-6** | Enrich `simulate` store with constrained state | `front/src/stores/simulate.ts` | Message `converged` | `capacityViolations`, `activeBounds`, `adjustedDemands` in the store | T4-4 |
| **P4-7** | Display violations in the results panel | `front/src/components/SimulationPanel.vue` | `capacityViolations` | Alert banner with list of violating nodes and margins | - |
| **P4-8** | Highlight nodes with violations on the 3D map | `front/src/components/CesiumViewer.vue` | `capacityViolations` | Red/orange nodes for violations, cyan by default | - |
| **P4-9** | Display active bounds and adjusted demands in the panel | `front/src/components/SimulationPanel.vue` | `activeBounds`, `adjustedDemands` | Lock icon next to constrained nodes, display `d_cible → d_ajusté` | - |

#### Tests for phase 4

| ID | Test | Type | Description |
|----|------|------|-------------|
| T4-1 | `test_network_store_loads_capacity_bounds` | Vitest | Store loads `flow_min_m3s` / `flow_max_m3s` from the API |
| T4-2 | `test_capacity_types_compile` | Vitest | TS types `CapacityBound`, `CapacityViolation` usable in a test |
| T4-3 | `test_ws_converged_message_with_violations` | Vitest | Message `converged` with `capacity_violations` parsed correctly |
| T4-4 | `test_simulate_store_handles_constrained_result` | Vitest | Store `simulate` exposes `capacityViolations` and `adjustedDemands` after convergence |

---

## Phase 5 - Integration and scientific validation tests

### Objective

Validate the constrained solver end-to-end, including physical consistency and comparison with the unconstrained solver

### Tasks

| # | Task | Files | Input | Output | Tests |
|---|-------|----------|--------|--------|-------|
| **P5-1** | E2E test of a constrained simulation via WebSocket | `back/tests/api_test.rs` | GasLib-11 with bounds | Converged result with violations/active bounds/adjusted demands | T5-1 |
| **P5-2** | Regression test: wide bounds ≈ unconstrained | `back/src/solver/capacity.rs` | GasLib-11, wide bounds (innodes at ±1100) | `\|P_contraint - P_libre\| < ε` | T5-2 |
| **P5-3** | Mass conservation test with constraints | `back/src/solver/capacity.rs` | Y-shaped network with bounds | `\|Σ Q_in - Σ Q_out\| < ε` on each node after optimization | T5-3 |
| **P5-4** | Monotonicity test of the objective function | `back/src/solver/capacity.rs` | GasLib-11 with tight bounds | Objective decreases (or stabilizes) at each outer loop | T5-4 |
| **P5-5** | Performance test: classical solver unchanged | `back/src/solver/capacity.rs` | GasLib-11 without bounds (classical mode) | Same runtime as unconstrained solver (no overhead if no bounds) | T5-5 |
| **P5-6** | Update `docs/science/equations.md` for section 7 | `docs/science/equations.md` | - | Complete formulation: distinction between slack/free variables, alternating method, 1D subproblem, convergence | - |
| **P5-7** | Update `docs/testing/README.md` | `docs/testing/README.md` | - | Commands for constrained tests, tuning environment variables | - |

#### Tests for phase 5

| ID | Test | Type | Description |
|----|------|------|-------------|
| T5-1 | `test_ws_constrained_e2e_gaslib11` | E2E | WS simulation with bounds, verifies complete `converged` message |
| T5-2 | `test_constrained_matches_unconstrained_wide_bounds` | Integration | Wide bounds → results agree within ±ε |
| T5-3 | `test_constrained_mass_conservation` | Integration | Mass conservation < 1e-4 with active bounds |
| T5-4 | `test_barrier_objective_monotone` | Integration | Objective decreases at each μ step |
| T5-5 | `test_constrained_no_perf_regression` | Bench | Solve time without bounds ≈ current solver runtime |

---

## Task matrix per agent

Each task is designed to be executable by an autonomous agent with a clear scope.

### Legend

- **Complexity**: S (small, <50 lines), M (medium, 50–200 lines), L (large, >200 lines)
- **Prerequisites**: tasks that must be completed before

### Full task matrix

| Task | Phase | Area | Complexity | Prerequisites | Main files | Success criterion |
|-------|-------|---------|------------|-----------|--------------------|--------------------|
| P0-1 | P0 | Backend/Model | S | - | `graph/mod.rs` | Compile, `flow_min_m3s`/`flow_max_m3s` in JSON |
| P0-2 | P0 | Backend/Parser | M | P0-1 | `gaslib/parser.rs` | T0-1 passes |
| P0-3 | P0 | Backend/Solver | S | P0-1 | `solver/capacity.rs` | T0-2 passes |
| P0-4 | P0 | Backend/Test | S | P0-2 | `gaslib/snapshots/` | `cargo test` insta OK |
| P1-1 | P1 | Backend/Solver | S | P0-3 | `solver/capacity.rs` | Struct `CapacityViolation` compiled |
| P1-2 | P1 | Backend/Solver | S | P0-3 | `solver/capacity.rs` | T1-1 passes |
| P1-3 | P1 | Backend/Solver | M | P1-1, P1-2 | `solver/capacity.rs` | T1-2, T1-3 pass |
| P1-4 | P1 | Backend/Solver | S | P1-3 | `solver/steady_state.rs` | T1-4 passes |
| P2-1 | P2 | Backend/Solver | S | P0-3 | `solver/capacity.rs` | T2-1 passes |
| P2-2 | P2 | Backend/Solver | M | P2-1 | `solver/capacity.rs` | T2-2, T2-3, T2-4 pass |
| P2-3 | P2 | Backend/Solver | S | P1-2 | `solver/capacity.rs` | T2-5 passes |
| P2-4 | P2 | Backend/Solver | S | P2-1 | `solver/capacity.rs` | Valid configuration defaults |
| P2-5 | P2 | Backend/Solver | L | P2-2, P2-3, P2-4 | `solver/capacity.rs` | T2-6, T2-7, T2-8 pass |
| P2-6 | P2 | Backend/Solver | S | P2-5 | `solver/capacity.rs` | T2-11 passes |
| P2-7 | P2 | Backend/Solver | M | P2-5, P2-6, P1-3 | `solver/capacity.rs`, `solver/mod.rs` | T2-9, T2-10 pass, public function exported |
| P3-1 | P3 | Backend/API | S | P0-1 | `api/mod.rs` | T3-1 passes |
| P3-2 | P3 | Backend/API | S | - | `api/mod.rs` | Struct `CapacityBoundDto` compiles |
| P3-3 | P3 | Backend/API | S | P3-2, P2-7 | `api/mod.rs` | T3-2 passes |
| P3-4 | P3 | Backend/WS | S | P3-2, P2-7 | `api/ws.rs` | T3-3 passes |
| P3-5 | P3 | Backend/API | M | P3-3, P3-4, P1-3 | `api/mod.rs`, `api/ws.rs` | T3-4, T3-5, T3-7 pass |
| P3-6 | P3 | Backend/WS | S | P3-5 | `api/ws.rs` | T3-5 passes |
| P3-7 | P3 | Backend/Export | S | P3-5 | `api/export.rs` | T3-6 passes |
| P4-1 | P4 | Frontend/Store | S | P3-1 | `stores/network.ts` | T4-1 passes |
| P4-2 | P4 | Frontend/Types | S | P3-6 | `services/api.ts`, `services/ws.ts` | T4-2 passes |
| P4-3 | P4 | Frontend/UI | S | P4-1 | `components/DemandControls.vue` | Sliders visually bounded |
| P4-4 | P4 | Frontend/UI | S | - | `components/SimulationPanel.vue` | Mode toggle visible and functional |
| P4-5 | P4 | Frontend/WS | S | P4-2 | `services/ws.ts` | T4-3 passes |
| P4-6 | P4 | Frontend/Store | S | P4-5 | `stores/simulate.ts` | T4-4 passes |
| P4-7 | P4 | Frontend/UI | M | P4-6 | `components/SimulationPanel.vue` | Violations displayed with margins |
| P4-8 | P4 | Frontend/UI | M | P4-6 | `components/CesiumViewer.vue` | Nodes in violation colored red/orange |
| P4-9 | P4 | Frontend/UI | S | P4-6 | `components/SimulationPanel.vue` | Active bounds + adjusted demands visible |
| P5-1 | P5 | Test E2E | M | P3-6 | `tests/api_test.rs` | T5-1 passes |
| P5-2 | P5 | Validation test | S | P2-7 | `solver/capacity.rs` | T5-2 passes |
| P5-3 | P5 | Validation test | S | P2-7 | `solver/capacity.rs` | T5-3 passes |
| P5-4 | P5 | Validation test | S | P2-7 | `solver/capacity.rs` | T5-4 passes |
| P5-5 | P5 | Performance test | S | P2-7 | `solver/capacity.rs` | T5-5 passes |
| P5-6 | P5 | Documentation | M | P2-7 | `docs/science/equations.md` | Section 7 complete |
| P5-7 | P5 | Documentation | S | P5-1 | `docs/testing/README.md` | Commands documented |

### Parallelism graph

```
P0-1 ──┬── P0-2 ── P0-4
       ├── P0-3 ──┬── P1-1 ── P1-3 ── P1-4
       │          ├── P1-2 ───────┘
       │          ├── P2-1 ──┬── P2-2 ──┐
       │          │          └── P2-4   │
       │          └── P2-3 ─────────────┤
       │                                ├── P2-5 ── P2-6 ── P2-7 ──┬── P3-3 ──┐
       └── P3-1 ── P4-1 ── P4-3        │                          ├── P3-4 ──┤
                                        │                          │          ├── P3-5 ── P3-6 ── P3-7
   P3-2 (independent) ─────────────────┘                          │          │
   P4-4 (independent)                                             │          │
                                                                   │          │
                                          P4-2 ── P4-5 ── P4-6 ──┤          │
                                                                   ├── P4-7  │
                                                                   ├── P4-8  │
                                                                   └── P4-9  │
                                                                              │
                                          P5-2, P5-3, P5-4, P5-5 (after P2-7)│
                                          P5-1 (after P3-6) ── P5-6 ── P5-7
```

### Critical paths

1. **Longest path**: P0-1 → P0-3 → P2-1 → P2-2 → P2-5 → P2-6 → P2-7 → P3-5 → P3-6 → P5-1 → P5-7
2. **Bottleneck**: P2-5 (outer loop alternation) - this is the most demanding task (~200 lines), but simpler than the old P2-8 as it does not require Jacobian modification.

### Maximum parallelism per wave

| Wave | Parallel tasks | Areas |
|-------|-------------------|----------|
| **V1** | P0-1, P3-2, P4-4 | Model, API types, UI toggle |
| **V2** | P0-2, P0-3, P3-1 | Parser, bounds, network API |
| **V3** | P0-4, P1-1, P1-2, P2-1, P2-4, P4-1 | Snapshots, violation, solver config, store |
| **V4** | P1-3, P2-2, P2-3, P4-3 | Verification, proximal 1D, physical demands, sliders |
| **V5** | P1-4, P2-5 | SolverResult, alternating loop |
| **V6** | P2-6, P2-7 | Infeasibility, public exposure |
| **V7** | P3-3, P3-4, P5-2, P5-3, P5-4, P5-5 | API, WS, validation tests |
| **V8** | P3-5, P4-2 | Routing, TypeScript types |
| **V9** | P3-6, P3-7, P4-5 | Messages, export, WS types |
| **V10** | P4-6 | Extended simulate store |
| **V11** | P4-7, P4-8, P4-9, P5-1 | UI results, 3D map, E2E test |
| **V12** | P5-6, P5-7 | Documentation |

---

## Conventions

### Naming

- Module : `solver/capacity.rs`
- Public structs : `CapacityBounds`, `CapacityViolation`, `ConstrainedSolverConfig`, `ConstrainedSolverResult`, `ConstrainedProgress`
- Public function : `solve_steady_state_constrained`
- Internal functions : `barrier_proximal_update_1d`, `compute_physical_demands`, `compute_node_effective_flows`, `clamp_initial_demands`
- API types: `CapacityBoundDto` (no tuple for JSON)

### Sign convention

- `d > 0` : injection (source)
- `d < 0` : withdrawal (sink)
- Bounds in code: `flow_min_m3s ≤ d ≤ flow_max_m3s` (signed, code convention)
- **⚠️ GasLib uses positive magnitudes for sinks.** The parser must invert and permute sinks: `flow_min_code = -flowMax_gaslib × conv`, `flow_max_code = -flowMin_gaslib × conv`. See details in P0-2.
- For sources and innodes, direct mapping.

### Constrained solver defaults

| Parameter | Value | Justification |
|-----------|--------|---------------|
| `ε` (bound margin) | `1e-6` m³/s | Keeps variables strictly within bounds |
| Tolerance Δd | `tolerance × 10` | Consistency with underlying Newton method |
| Max outer iterations | 15 | Sufficient for strategies A and B; stagnation safeguard at 3 iter |
| Max inner Newton iter | Identical to current `max_iter` | No change |
| Proportional reduction factor (strategy A) | 0.95 | Under-relaxation to avoid oscillations |

**Note on μ (strategy B only):** the barrier parameter $\mu_0$ must be proportional to the demand scale. Recommended value: $\mu_0 = 0.01 \cdot \max_i |d_i^{\text{cible}}|^2$. This scaling prevents barrier terms from being negligible (μ too small) or dominant (μ too large) relative to the quadratic objective.

### Demand initialization

When the constrained solver starts:
1. `d_i = d_i^cible` (scenario demand) for unbounded nodes.
2. `d_i = clamp(d_i^cible, d_min + ε, d_max - ε)` for bounded nodes.
3. Initial pressures use `initial_pressures_bar` if provided (warm-start), otherwise 70 bar uniform.

### Backward compatibility

- Omitting `capacity_bounds` and `mode` → unchanged behavior.
- `SolverResult.capacity_violations` defaults to `Vec::new()` → JSON remains unchanged (`skip_serializing_if = "Vec::is_empty"`).
- `ClientMessage::StartSimulation.capacity_bounds` and `mode` are `Option<…>` → existing WS messages function correctly.
- `NodeDto` gains `flow_min_m3s: Option<f64>` and `flow_max_m3s: Option<f64>` → both fields are nullable and existing clients ignore them.

### MVP boundaries and future evolutions

| MVP limitation | Impact | Future evolution |
|------------|--------|-----------------|
| Strategy A (proportional reduction) - not mathematically optimal | The solution respects bounds but does not formally minimize the deviation from the target | Strategy B (proximal barrier) for optimality |
| No pressure bounds in optimization | Pressure violations are detected but not automatically corrected | Pressure bounds as constraints in optimization (already parsed: `pressure_lower_bar`/`pressure_upper_bar`) |
| No formal convergence guarantee | The stagnation safeguard protects, but some pathological networks might oscillate | KKT coupled method (proven superlinear convergence) for > 1000-node networks |
| No optimization of compression | The energy cost of compressors is not considered | Compression cost included in the objective function |
| Fixed objective function (least squares) | The user cannot choose between min-deviation, min-cost, max-throughput | Extensible architecture (`ObjectiveFunction` trait) |
