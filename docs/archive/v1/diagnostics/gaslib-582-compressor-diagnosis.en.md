> English translation. [Archived v1 source](gaslib-582-compressor-diagnosis.md) preserved verbatim.

# GasLib-582 - compressor diagnostics (mild_618, June–July 2026)

> Core archive 0.2.x. The behaviors and results described correspond to this version.

> December 2026 review. The phases below trace the tests on the old engine. Feasibility at full load under the corrected law in 0.2.0 remains undetermined. [Scientific audit](../../../science/audit-2026-12.md#1-critical-observations)

> ⚠ **Retraction (Phase VIII, July 2026)**. The claims of “real topological infeasibility”,
> “no hydraulic supply” and “capacity = 0 even at zero flow” for sink_88/83/108
> in Phases II to VII-bis below are **withdrawn**. They arose from
> the solver’s handling of pressure anchors (slack 51 bar + sources 70 bar + hubs in conflict,
> read from a non-converged state), not a real infeasibility. A reachability probe at zero flow
> with a single anchor (source_14 = 86 bar) shows that sink_88/83/108 reach ~86 bar, well
> above their contractual lower bounds (26/21/16 bar), and that passive control valves
> allow pressure to pass through. Furthermore, anchoring sources to their `pressureMax` `.net` (51-121 bar) makes
> sink_122 and sink_125 feasible. The correct scientific status: zero-flow feasibility demonstrated,
> full nomination feasibility **open** (requires a NoVa global solver;
> local solver non-convergence is not proof of infeasibility, Pfetsch et al. ZIB-12-41).
> See the section "Phase VIII" at the end of the document and `docs/science/validation.md`.

Reference document on architecture and decisions. Loaded benchmark [gaslib-582-compressor-bench.md](gaslib-582-compressor-bench.en.md).

## Semantics of GasLib (mild_618)

| Scenario condition | GasLib interpretation | GazFlow MVP solver |
|--------------------|---------------|---------------------|
| Inlet/outlet with nominated Q | Equality on Q; envelope P (min/max) = **inequality**, not imposed in Newton | Q in equality; P free (bounds `.net` verified a posteriori in `pressure_violations`) |
| Pressure slack node (`sink_109`) | P reference fixed; Q **unknown** | P fixed; Q nominal **removed** (`effective_solver_demands`) |
| Pressure anchors at `innode_*` / hubs | Not a standard GasLib condition | Numerical closure DOF (refinement bench) |
| v18 `contract_flow_relaxed` | **Violation** of nominated Q | Removal of Q on worst boundaries (opt-in bench) |

The JSON field `boundary_nomination_slips` lists the flow rate deviations on `source_*` / `sink_*` at Q≠0 (excluding slack and softened boundaries): useful to quantify the fidelity of nomination in partial acceptance.

## Current status (July 2026, post Phase VII-bis)

| | |
|--|--|
| Dataset | GasLib-582, `nomination_mild_618` |
| Historical status of the calculation with intact nomination | `contract_violation` on a non-converged state (~23.4 m³/s without soft setpoint, ~61.9 with soft penalty) |
| Target tolerance preset robust | 3×10⁻³ m³/s |
| Marginal sinks | `sink_88`, `sink_83`, `sink_108` and `sink_122` deficit in the computed state. `sink_125` reached bounds with anchoring of `source_25`. |
| NoVa verdict | Phase VIII re-examines the initial diagnosis under multiple anchors. Feasibility under full load remains undetermined. |

> The Newton residual reported is the maximum of the nodal mass imbalances. Phases II to VII-bis read the pressure diagnosis `contract_violation` on non-converged states.

## Design decision, option 1

**Operating ratio** = catalogs `.cs` (map/stages), **capped** by pressure bounds `.net`.

```text
compressor_ratio_max          ← .cs (~1.08 per stage)
compressor_pressure_cap_ratio ← .net (4.09 transport, 2.10 south)
effective_ratio = clamp(map(Q, p_in), operating, cap)
```

The ratio **4.09 is not an operating degree of freedom**. It is an equipment limit.

## Solver architecture

```text
Continuation (demand ramp 0→1)
    ↓
Hybrid Newton (MVP P² + gravity + regulators)
    ↓  [v17: P² coefficient from map, frozen per Jacobian evaluation]
    ↓  [v19 opt-in: ∂coeff/∂Q, ∂coeff/∂P_in - still P², no enthalpy]
Compressor outer loop (apply_compressor_map_updates)
    ↓
Partial acceptance if residual > tol  [disable with GAZFLOW_COMPRESSOR_STRICT_NEWTON=1]
    ↓
Post-solve refinement (v16–v18), innode anchors + optional Q removal (benchmark)
```

**Important**: v17/v19 does not couple a nodal enthalpy balance. The map provides an adiabatic head converted into an isentropic ratio and then into a coefficient P².

## Pressure anchoring scenario (v13–v16)

| Type | Example for mild_618 |
|------|------------------|
| `pressure_slack` | `sink_109` (Q removed from demand requests) |
| `balance_hubs` | `sink_2`, `sink_96` |
| `boundary_spine_anchors` | `source_17` |
| `junction_anchors` | `innode_381`, `innode_315` |
| `mass_balance_anchors` | `innode_420` |

Over-anchoring (>2–3 junctions) degrades the residual (~3.6 m³/s observed).

## Residual history (nomination intact except v18*)

| Step | Effective residual | Comment |
|-------|-----------------|-------------|
| v4 | 5.0 | baseline Option 1 |
| v13 | 3.0 | hubs `sink_2` |
| v14–v17 | **2.045** | junctions; in-Newton without gain |
| v18* | ~2.000 | *Q removed on 4 boundaries - outside nomination |
| v19 | 2.045 | head-Jac off, ON = 2.045 (single run) |
| v20 | 2.159 | cap in-Newton softened (opt-in, no gain) |
| v21 | **2.045** | H_map ↔ H_req closure (opt-in, = baseline) |
| v22 | **2.045** | explicit H equation + T_out downstream (opt-in, = baseline) |

## Dropping nominated Q (v18), scientific limitations

`try_relax_contract_boundary` removes the nominal Q on the worst `source_*`/`sink_*` (threshold 1.5 m³/s, max 3/pass). **Disabled by default** (`GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT=0`); enable only for benchmark experiments. This is **not** a contractual P/Q relaxation in GasLib: the pressure envelopes of `.scn` are not imposed to the solver anyway.

**Limitations**

1. **Nomination violation**: the solver no longer imposes mild_618 flows at these nodes. Always check `nomination_mass_balance` in the JSON diag.
2. **Threshold 1.5 m³/s**: close to partial accept floor (~2) - risk of confusing symptom with lever.
3. **Improvement gate** (July 2026): revert if the pass does not improve the residual (as with anchors `innode_*`). Previous runs "2.000" used a variant that preserved relaxations without gain.

`GAZFLOW_RELAX_DUAL_PRESSURE_CONTRACTS=1` (29 nodes): degrades (~2.11 m³/s) - rejected.

## In-Newton coupling (v17) and Jacobian (v19)

**v17** (`GAZFLOW_NEWTON_COMPRESSOR_MAP=1`): bootstrap Q → `find_operating_point_for_mode` → `had_to_pressure_ratio` → coeff P², semi-implicit (coeff frozen by Jacobian evaluation). Result mild_618: **identical** to outer loop only (2.045 m³/s).

**v19** (`GAZFLOW_NEWTON_COMPRESSOR_HEAD_JAC=1`) : numerical derivatives ∂coeff/∂Q and ∂coeff/∂P_in with Picard correction on ∂dp/∂π. **Not an enthalpy model**; OFF by default (slight regression when ON). No gain at floor.

**v20** (`GAZFLOW_COMPRESSOR_ENTHALPIC=1`) : Implicit map coupling in Newton with configurable achieved-ratio (`GAZFLOW_COMPRESSOR_ENTHALPIC_OVERSHOOT`, default 1.08) and implicit head derivatives. `head_required_from_pressures` available for v21. Single benchmark run, **2.159 m³/s** (slight regression vs 2.045; remove entirely the cap → ~3 m³/s). Optional, default off.

**v21** (`GAZFLOW_COMPRESSOR_ENERGY_CLOSURE=1`) : explicit closure of `H_eff = (H_map + H_req)/2` with `H_req(P_in,P_out)` and derivatives ∂coeff/∂P_aval. Single benchmark run, **2.045 m³/s** (= baseline v17, no gain). Optional, default off.

**v22** (`GAZFLOW_COMPRESSOR_ENERGY_EQUATION=1`) : explicit penalty `H_map − H_req` in Δ(P²) + isentropic downstream T_sortie. Single benchmark run, **2.045 m³/s** (= baseline). Opt-in, default off.

## Phase I-bis - pressure envelopes (July 2026)

| Bench | Residual | Pressure violations | Notes |
|-------|--------|--------------|-------|
| partial acceptance + envelope post-check | **2.159** | **11** | standard hubs, unchanged nomination |
| in-Newton soft (w=0.01) | **2.045** | **11** | = mass balance baseline, envelopes visible |
| strict Newton | **failure @ 3.0** | n/a | partial accept off → no false “ok” at 2.045 |

### Analysis of 11 violations (mild_618, in-newton w=0.01)

**10/11** : `sink_*` **named** (Q imposed, slip \|Q\| ≪ 2 m³/s) whose resolved pressure is **below the lower scenario bound**:

| Node | Computed pressure | Scenario lower bound | Difference | Q nominal (m³/s) |
|------|----------|----------------|-------|------------------|
| `sink_122` | 4.2 bar | **74.0 bar** | −69.8 bar | −10.4 |
| `sink_125` | 10.7 bar | 41.0 bar | −30.3 bar | −8.0 |
| `sink_88` | 2.5 bar | 26.0 bar | −23.5 bar | −7.2 |
| `sink_83` | 2.0 bar | 21.0 bar | −19.0 bar | −4.0 |
| `sink_42`, `47`, `55` | ~4 bar | 5.5–7 bar | ~1–3 bar | low |

**1/11** : `innode_3` (internal node, `.net` bound 61.9 bar, outside the `.scn` envelope).

**Operational interpretation**. The result cannot be attributed to an artifact involving sinks at Q≈0 and 51 bar. The solver finds a state with **locally low pressure** (~2–11 bar) at exits with contractual pressure floors of **5–74 bar**, while enforcing Q. The most extreme case is `sink_122` (branch `innode_49` → `shortPipe` → `source_10`) at 4 bar against a contractual range of 74–81 bar.

The JSON diag now exposes `scenario_pressure_slips` (sorted by shortfall, flag `from_scenario_envelope`).

**Phase I-bis conclusion.** The **~2 m³/s** floor coexists with **systematic violations of the P envelopes** for dual Q+P contracts. Neither a post-check alone nor a weak soft penalty (w=0.01) resolves this.

## Phase I-c - active dual Q+P contract (July 2026)

Flag `GAZFLOW_SCENARIO_BOUNDARY_ACTIVE_ENVELOPES=1` :
- Active P envelopes + in-Newton penalty (default **1 m³/s per bar**)
- Partial acceptance blocked if the scenario pressure violation > tolerance
- To allow partial acceptance, set `GAZFLOW_SCENARIO_BOUNDARY_PARTIAL_ACCEPT=1`

### Smoke results (refinement=0, ~3 min in parallel)

| Tag | Status | Mass residual | P violations in scenario |
|-----|--------|-----------------|------------------------|
| `nominal-smoke` | ok (partial) | **2.045** m³/s | 1 (`innode_3`) |
| `phase-ibis-in-newton-smoke` | ok (partial) | **2.11** m³/s | **11** (worst at `sink_122` −69.8 bar) |
| `phase-ic-dual-contract-smoke` | **error** | - | **69.8 m³/s** (contractual criterion) |

**Interpretation**: the dual contract no longer hides infeasibility. The partial accept at 2.045 m³/s previously masked 11 pressure violations; the active mode fails honestly with a contractual residual dominated by `sink_122` (4.2 bar vs. 74–81 bar, Q=−10.4 m³/s imposed).

This is not a numerical bug: the MVP P² imposes Q but does not couple the upstream pressure to the contractual floor levels. The anchoring at `innode_*` or floor-anchor does not resolve the GasLib semantics.

### Bench

```bash
./scripts/bench-gaslib-582.sh phase-ic-dual-contract        # ~2.5 min (explicit failure)
./scripts/bench-gaslib-582-parallel.sh 3 nominal-smoke phase-ibis-in-newton-smoke phase-ic-dual-contract-smoke
```

Artefacts : `/tmp/582-phase-ic-dual-contract.json`, `/tmp/582-phase-ic-dual-contract-smoke.json`.

### Phase II - shortPipe merging and supply diagnostics (July 2026)

Flag `GAZFLOW_SCENARIO_SHORTPIPE_MERGE_BOUNDARIES=1` (auto with dual contract):
- alias pressure: `source_*` slave → `sink_*` master in Newton
- Net Q on the master; shortPipe removed from the hydraulic graph
- upstream pipes of `source_*` reconnected to `sink_*`

JSON diag: `status="contract_violation"` (solved honestly, exit 1), `boundary_pressure_supply` (upstream deficit due to violation).

### Phase II smoke results (refinement=0)

| Config | Status | Residual | sink_122 P | Upstream gap |
|--------|--------|--------|------------|-----------|
| dual-contract | contract_violation | **69.32** m³/s | 4.69 bar | 69.3 bar |
| enthalpic (`ENTHALPIC=1`) | contract_violation | **69.32** m³/s | 4.69 bar | 69.3 bar |

**Enthalpic compressor: no effect** (identical residual). Diagnostic `boundary_pressure_supply` :

```
sink_122  need=74.0  max_up=4.69   gap=69.3 bar
innode_3  need=61.9  max_up=9.58   gap=52.3 bar
sink_125  need=41.0  max_up=10.91  gap=30.1 bar
sink_88   need=26.0  max_up=2.48   gap=23.5 bar
sink_83   need=21.0  max_up=4.81   gap=16.2 bar
```

**Phase II identifies the model as the root cause**: Regardless of continuation (`1.0`, `0.3,0.6,1.0`, `0.05…1.0`), the solver converges to the **same** low-pressure state (sink_122 = 4.69 bar, core ~9 bar). This is the P² model solution. Continuation did not collapse.

- GasLib-582 sources: `pressureMin=1.01 bar`, `pressureMax=121 bar`, but the MVP imposes **Q only** at entries and leaves P free.
- A single reference pressure P: slack `sink_109` at 51 bar.
- The solver selects the minimal P satisfying the mass balance from inlets at ~4 bar to exits at 4–11 bar.
- `sink_122` requires 74 bar, > slack at 51 bar: **physically infeasible** without a compressor on the branch (no compressor on innode_49→…→sink_122).
- Compressors: `flow_m3s=0` (none on violating branches; enthalpic considerations do not help).

The dual contract honestly identifies this contractual infeasibility. This exposes a limitation of the Q-only MVP model.

## Phase II - decisive test: anchoring entries in transport regime (July 2026)

Flag `GAZFLOW_ENTRY_TRANSPORT_ANCHOR=1` (`GAZFLOW_ENTRY_TRANSPORT_ANCHOR_BAR=70`): fixes P at named entries (transport regime), releases their Q. Scientific test: distinguishes low-pressure artifact (unique reference exit-slack) from real infeasibility.

### Results (entries anchored, dual contract active)

| Config | Residual | sink_122 | sink_125 | sink_88 | Notes |
|--------|--------|----------|----------|---------|-------|
| dual contract (free inlets) | **69.3** m³/s | 4.7 bar (viol 69) | 10.9 bar | 2.5 bar | entries at 4 bar (non-physical) |
| entry-anchor 70 bar | **23.5** m³/s | **solved** | 34.6 bar | 2.5 bar | −66 %; partial transport regime |
| entry-anchor 80 bar | **23.5** m³/s | solved | 34.6 bar | 2.5 bar | 80 bar does not help sink_88 |
| entry-anchor + enthalpic | **23.5** m³/s | solved | 34.6 bar | 2.5 bar | enthalpic does not help (comp. off) |
| entry-anchor + refinement=4 | **23.5** m³/s | solved | 34.6 bar | 2.5 bar | refinement does not help |

**Scientific conclusion**
1. The low-pressure state (entries at 4 bar) was **partially an artifact** of the unique reference exit-slack. Anchoring entries at 70 bar resolves the main issue at `sink_122` (74 bar) via shortPipe merge and achieves a partial transport regime.
2. The residual drops from 69.3 to **23.5 m³/s** (−66 %), stable across all variants (80 bar, enthalpic, refinement).
3. Two categories of residual violations:
   - **Pipes fed but with large pressure drop** (`innode_3` max_up=70 bar / node 9 bar, `sink_125` max_up=70 / 34.6 bar): compressor OFF on the path →; compressor activation required.
   - **Pipes not fed** (`sink_88` max_up=2.5 bar, `sink_83` max_up=4.95): no high-pressure entry reaches these pipes → **real infeasibility** without a new compressor/infrastructure.

This is exactly the problem of **validation of nominations** as described in the GasLib literature (Pfetsch, Geißler et al.): a nomination is feasible if and only if there exist active element settings (compressors) satisfying the bounds. The remaining residual (23.5 m³/s) is the minimal violation that compressors must eliminate.

## Next steps (Phase II follow-up)

1. **Activate compressors on fed branches**: `innode_3`, `sink_125` have upstream pressure (70 bar) but a large pressure drop. Check why compressors are OFF (r² cap, map, outer loop) and activate them.
2. **Unfed branches** (`sink_88`, `sink_83`): confirm topological infeasibility (no compressor along the path). Negative result valid = requires investment for nomination.
3. **Model validation of nominations**: compressors as decision variables, minimizes P violation (NLP feasibility).

Phase I aimed at a residual of **3×10⁻³ m³/s** at the nominal load of `mild_618`. The reported residual, of 23.5 m³/s, exceeded this target. The pressure deficit on `sink_88` is re-examined in phase VIII.

## Phase II - shortPipe alias correction and pressure probe (July 2026)

### Root bug: the alias shortPipe overwrote the transported pressure of anchored entries.

The compressor investigation found that stations `compressorStation_1/2/3` (9 bar inlet, ratio 1.08) are **choked** (actual volumetric flow ~10 m³/s >> choke line ~2 m³/s on the turbo map) → degenerate ratio. The issue originates at the inlet pressure of 9 bar.

Sensor `GAZFLOW_DIAG_PROBE_NODES` (commit 2886fc1) on branch `innode_3`:

| Node | fixed_bar | P before fix | P after fix |
|------|-----------|-------------|-------------|
| `source_22` | 70 | **9.16** | **70.00** |
| `source_26` | 70 | 64.97 | 70.00 |
| `source_27` | 70 | 64.98 | 70.00 |
| `source_28` | 70 | 70.00 (uncoupled) | 70.00 |
| `innode_3` | - | 9.16 | **69.97** |
| `innode_14` | - | 9.32 | 71.48 |

**Root cause**: `source_22` is coupled via shortPipe to `sink_114` (`detect_shortpipe_boundary_pairs`). The shortPipe merge treated the source as a **dependent node** of the sink; `sync_pressures` then copied the low pressure from the sink (~9 bar) to the source, **overwriting** its `pressure_fixed_bar=70`. `source_28` (uncoupled) remains at 70 - hence partial transport regime.

**Fix** (`back/src/solver/newton.rs`, `ShortPipeAliasContext::from_network`) : we skip pairs whose source has `pressure_fixed_bar.is_some()`. The anchored source remains master with fixed pressure; the high-conductance shortPipe propagates 70 bar to the sink and to the downstream innode. After fix, `innode_3` changes from 9.16 to **69.97 bar** - the flagship `innode_3` (shortfall 52.8 bar) is **resolved**.

### Deficits observed in phase II at sink_88 and sink_83

After correction, the residual 23.5 m³/s is **dominated at 100 %** by `sink_88` (P=2.52, lower=26.01, gap=23.50) :

| Node | P (bar) | lower (bar) | gap (bar) | max_upstream | hops | diagnostic |
|------|---------|-------------|-----------|--------------|------|------------|
| `sink_88` | 2.52 | 26.01 | **23.50** | 2.52 | 3 | infeasible |
| `sink_83` | 2.01 | 21.01 | 15.96 | 5.06 | 12 | infeasible |
| `sink_108` | 7.18 | 16.01 | 7.48 | 8.54 | 14 | infeasible (partial) |
| `sink_125` | 34.88 | 41.01 | 0 | 70.00 | 14 | fed, friction |
| `sink_122` | 69.98 | 74.01 | 4.04 | 69.98 | 5 | entry anchor 70 < bound 74 |

**Topological trace** (`.net`): `sink_88` and `sink_83` are connected to sources (source_22, source_28) but via **43 to 57 pipe hops**. The control valves are modeled as quasi-transparent (no throttling, `steady_state.rs` l.235), thus the pressure drop 70 → 2.5 bar is **pure friction** over a long distribution route. No compressor is located on these paths.

The phase II calculation involved pressures below the bounds at `sink_88` and `sink_83`. Phase VIII reexamines the initial feasibility conclusion based on anchoring conditions.

### Conclusion Phase II

- The low-pressure artifact (entries at 4 bar) is **eliminated** by anchoring entry transport plus the alias shortPipe correction. The transport regime (70 bar) now propagates all the way to the fed branches.
- The phase II calculation ends with a residual of 23.5 m³/s and a deficit on `sink_88` and `sink_83`.
- `sink_125` (fed, friction 70→35) and `sink_122` (entry 70 < bound 74) are marginal: activation of the compressor along path `innode_63→innode_53` (CS4, ratio 1.226) could remedy this.
- The following phases explore compressor settings and pressure conditions.



1. **GasLib boundary model**: equality/inequality dual Q+P at physical level (no soft penalty only).
2. **ShortPipe coupling**: same physical node `sink_*` ↔ `source_*` - unique pressure, net flow.
3. **Compressor / enthalpy**: raise the mass floor if the network can physically support the P floors.

Objective Phase I: convergence with the original nomination to **3×10⁻³ m³/s** on mild_618 (**not achieved**; root cause identified: contractual infeasibility of P under MVP Q-only).

## July 2026 decision: status 582 accepted, GasLib-11 placed in quarantine

At the end of Phase II (alias correction + sensor), the balance is:

- **582 (mild_618) - status accepted**:
  - `sink_88` / `sink_83`: topological infeasibility **real** (43–57 hops of distribution without compressor, control valves nearly transparent, pressure drop 70 → 2.5 bar due to pure friction). Negative valid result from the validation problem of nominations: the nomination requires investments (compression or reinforcement) to be satisfiable.
  - `sink_122` (entry 70 < bound 74) and `sink_125` (fed by 70 → 35 bar due to friction): **marginal**. A compressor is present on the path (`innode_63 → innode_53`, CS4 ratio 1.226); its activation could close the remaining gap. This is the advancement path selected (Phase III).
  - Unchanged baselines, nominal 2.045 m³/s and inlet anchor 23.50 m³/s.

- **GasLib-11 - in quarantine** (`#[ignore]`, commit `a9b03aa`): test `test_gaslib_11_vs_reference_solution` failed at ~8% on `exit02`, but the failure is not a model bug. Full diagnosis in [gaslib-11-quarantine.md](gaslib-11-quarantine.en.md): `.scn` underdetermined (no entry pressure fixed) + automatically generated reference violating native `pressureMax` constraints of `.net` (N05/exit02/exit03 at 75.6 bar > 70/60). Invalid oracle; the compressor CS02 correctly applies its ratio 1.08. The prototype "pressureMax native bounds + compressor cap" has been reverted (makes GasLib-11 infeasible, neutral on 582). Reactivation conditioned to an official oracle ZIB `.sol` or to a physical anchoring + feasible network under strict bounds.

## Phase III - compressors as decision variables (follow-up, July 2026)

Next implementation step: treat compressors as **decision variables** (« validation of nominations » model) rather than blindly pushing the ratio. Objective: close marginal gaps `sink_122` (4 bar) and `sink_125` (6 bar) by selectively activating CSs present on fed paths, without affecting topologically infeasible branches (`sink_88`/`sink_83`).

Open modeling choices: on/off boolean per CS (MINLP relaxed) versus bounded continuous ratio, startup cost, selection strategy (greedy on shortfall versus global solve). Details to be defined at launch.

## Phase III - compressors as decision variables (July 2026, implemented)

Scientific framework: relaxation of the NLP problem of **validation of nominations** (NoVa, Pfetsch/Geißler/Koch/Morsi/Schmidt - ZIB-Report 12-41). The compressor ratio `r ∈ [r_min, r_cap]` is treated as a continuous decision variable, and the outer-loop minimizes the total slack of bound violations for P scenario by coordinate descent (one CS at a time, re-solve, gate on decreasing slack plus revert to the best state).

### Implementation (opt-in, default OFF)

- Flag `GAZFLOW_COMPRESSOR_DECISION_VARIABLES=1` (`back/src/gaslib/scenario.rs`).
- Pure helper `decision_ratio_target(current, p_in, deficit, cap, min_fed_p_in)` (`compressor_loop.rs`): `r_target = (p_in + deficit)/p_in`, clamp `[current, cap]`, skip if branch unpowered (`p_in < 5 bar`) or deficit is zero. Unit tests included.
- `downstream_bounded_sinks(network, cs_outlet)` (`flow_topology.rs`): unoriented BFS from the **compressor outlet**, traverses active `Pipe`/`ShortPipe`/`Valve`/`Resistor`/`ControlValve` (quasi-transparent CV in MVP), does not traverse an active compressor. Dedicated traversability function **`traversable_for_decision_reach`** to avoid impacting shared traversability (`reaches_merge_inlet`/`estimated_map_flow_m3s`) and preserve baselines.
- `apply_compressor_decision_updates` replaces `apply_compressor_map_updates` in `solve_with_compressor_map` when the flag is ON; the existing outer-loop (best_slack + revert) is reused.
- JSON diagnosis `compressor_decision_report` (by CS: `ratio_before/after`, `p_in_bar`, `downstream_deficits[]`, `total_slack_before/after`).

### Smoke results (entry-anchor 70 + dual contract + shortpipe merge)

| Config | Residual | Final ratios | Projected slack |
|--------|--------|---------------|---------------|
| baseline (flag OFF) | **23.4957** m³/s | 1.08 (all) | - |
| decision ON | **23.4957** m³/s | 1.08 (all, **reverted**) | 66.8 → 24.4 (projection) |

The decision pass **does raise the ratios** (1.08 → ~1.21) and projects a drop in slack from 66.8 → 24.4 bar, but the outer loop **reverts** to 1.08. Solving again at ratios of 1.21 fails to reduce the actual slack, so the revert-to-best gate restores the baseline state. The final slips match the baseline (`sink_88` 23.5, `sink_83` 19.0, `sink_125` 6.1, `sink_122` 4.0…).

### Scientific finding on the soft compressor model

The compressor coupling in the MVP is **soft**: `compressor_pressure_from_coeff` (`steady_state.rs` L331) treats the compressor as a "pipe" `P_to² ≈ coeff·P_from² − terme_de_frottement` with `coeff = r²`, softened by `effective_compressor_pressure_from_coeff` (overshoot cap `COMPRESSOR_ACHIEVED_RATIO_OVERSHOOT = 1.03`). Raising `r_max` to 1.21 **does not apply** `P_out = 1.21·P_in` as a hard constraint: the flow rate adjusts, the downstream pressure does not follow, and deficits at distant sinks (14 hops, friction 70 → 35) do not reduce. Additional symptom: the reported compressor flows in measurement mode (~1.9 M m³/s) are non-physical, consistent with a degenerate soft coupling.

Consequence: **NoVa coordinate descent cannot reduce the violation** on the current soft model. The ratio is not a genuine feasible decision variable.

### Marginal sinks - topological assessment

- `sink_122` (gap 4.0 bar) : **pinned to 70 bar** by the anchor entry-transport via the shortPipe_55 merge (`sink_122 ↔ source_10`, source anchor master). No compressor can lift it (CS4 is already at ratio 1.08 > target 1.058; and `sink_122` is fixed by the anchor, not by the outlet of CS4). Not closable by a decision variable - would require raising the entry anchor to 74 bar.
- `sink_125` (gap 6.1 bar) : fed by friction from 70 bar (14 hops), topologically reachable from compressor outlets (after inclusion of ControlValve/Resistor in the BFS), but **not lifted** in practice by the soft ratio (see above).
- `sink_88` / `sink_83` (23.5 + 19.0 bar) : **hydraulically unpowered** (long distribution branch, no high pressure upstream). Not closable by any compressor. Real topological infeasibility confirmed.

### Conclusion Phase III + next step

The NoVa infrastructure (decision variable ratio continuous + slack descent) is in place and correct, but **ineffective on the soft compressor MVP model**. For NoVa feasibility to function, a **hard compressor coupling** is required: `P_out = r · P_in` as a constraint (r ∈ [r_min, r_cap] DOF), instead of the soft coefficient P². This is the NLP/MINLP formulation from the literature (Pfetsch et al., "compressor outlet pressure setpoint" model). This represents a deeper solver change (rewriting the compressor term in the Newton Jacobian + equality constraint on P_out), to be framed as Phase IV.

Status: baseline 582 preserved (flag OFF = 2.045 nominal / 23.50 entry-anchor, unchanged). GasLib-11 remains in quarantine.

## Phase IV - hard compressor coupling (July 2026, implemented and verified)

To make the feasibility of NoVa effective (Phase III demonstrated that the soft model blocks pressure drop), the literature (Pfetsch/Geißler, ZIB-Report 12-41) imposes a **hard coupling** `P_out = r · P_in` ("compressor outlet pressure setpoint") in place of the soft coefficient P². Phase IV was reattempted with targeted effort (starting with a trivial network, then 582) following the failure of the first attempt (ratio-alias with ad hoc Jacobian redirection, reverted).

### Approach adopted: reuse of the existing alias shortPipe plus a pipe-by-pipe pressure factor.

Unlike the previous attempt (which avoided remapping `slave→master` and implemented a custom Jacobian redirection, source of numerical bugs), the stabilized version **reuses the existing alias remapping** and adds a pressure factor per pipe endpoint:

- optional flag `GAZFLOW_COMPRESSOR_HARD_COUPLING=1` (active only with `GAZFLOW_COMPRESSOR_DECISION_VARIABLES=1` and `GAZFLOW_SCENARIO_SHORTPIPE_MERGE_BOUNDARIES=1`);
- `ShortPipeAliasContext` extent: the compressor outlet `b` becomes slave to the inlet `a` with `P_b² = r²·P_a²` (field `slaves: Vec<(slave, master, ratio_sq)>`, `ratio_sq = 1` for existing shortPipe, `r²` for compressor outlets);
- the compressor arc is **removed from the flow graph** (`filter_map` skips `CompressorStation` in hard-coupling mode);
- the mass-balance fusion (remap `resolve` + merge demand) is **inherited** from the shortPipe mechanism;
- `IndexedPipe` gains two fields `from_pressure_factor` / `to_pressure_factor` (default 1.0; = `r²` when the raw endpoint is a coupled compressor outlet);
- in `pipe_flow_derivatives` (and the initial physical Jacobian), effective pressures at endpoints are `factor · P²_nodal`, and conductances are remultiplied by the factor to remain expressed relative to nodal pressures → in the Jacobian, **without ad hoc column redirection**;
- `sync_pressures` applies `P_slave² = ratio_sq · P_master²` at each iteration ;
- diagnostic `compressor_hard_coupling_report` (declared ratio vs achieved ratio `P_out/P_in`, coupling residual).

The interest of this approach: the gravity term and the pipe equation are evaluated at the **effective physical pressures** (`r·P_in` at outlet), thus no special case for gravity/enthalpy. The baseline is preserved (`ratio_sq = 1` for shortPipe, → identical behavior outside hard-coupling).

### Validation on a trivial network

Network: source (50 bar fixed) → compressor (r = 1.5, cap 1.5, non-« transport » to avoid outer-loop blending) → pipe → sink (−5 m³/s). Test `test_hard_coupling_enforces_ratio_on_trivial_network` (serial):

```
P_M = 75.0 bar = 1.5 · P_S   (hard coupling satisfied to within 0.5 bar)
```

The coupling is **exactly enforced** on the trivial network.

### Smoke results 582 (entry-anchor 70 + dual contract + shortpipe merge + decision + hard-coupling)

Compressor outlet pressures (sensor `GAZFLOW_DIAG_PROBE_NODES`):

| outlet | Phase II (soft) | Phase IV (hard) | Δ | Achieved ratio |
|--------|-----------------|-----------------|---|---------------|
| innode_389 (CS1) | 77.16 | **117.58** | +40.4 | 1.487 |
| innode_13 (CS2) | 74.64 | **96.57** | +21.9 | 1.507 |
| innode_10 (CS3) | 73.10 | **92.65** | +19.6 | 1.507 |
| innode_53 (CS4) | 70.52 | **76.87** | +6.4 | 1.233 |
| innode_402 (CS5) | 72.18 | 72.18 | 0.0 | 1.080 |

**Hard coupling is enforced on the 5 compressors** (`P_out = r_atteint · P_in` exact, verified: 117.58/79.09 = 1.487 ; 96.57/64.07 = 1.507 ; etc.). The outlet pressures are raised from **+6 to +40 bar** compared to the soft model. The Phase III blocker (declared ratio not transmitted to outlet pressure) is **lifted**.

> ⚠ **Caveat (Phase V)** : the achieved ratio (1.487 for CS1) is **map-driven** (`apply_map_ratios_after_continuation_step` fixes `compressor_ratio_max` to the target map for operating point), **not capped by `pressureOutMax`** (86 bar for CS1). 1.487·79 = 117 bar > 86: the coupled outlet pressure **violates the compressor's physical limit**. The hard coupling enforces `r·P_in` well, but the `r` used is not physically attainable. This is a map capping bug (the target map is not capped by `pressureOutMax/P_in`), **corrected in Phase VI** (dynamic capping `pressureOutMax/P_in`). The NoVa verdict for marginal sinks does not depend on this (see Phase V: they are not fed by the compressor).

Marginal sinks (shortfall bar) :

| sink | Phase II (soft) | Phase IV (hard) |
|------|-----------------|-----------------|
| sink_125 | 6.14 | 6.13 (unchanged) |
| sink_122 | 4.04 | 4.06 (unchanged) |
| sink_108 | 8.83 | 8.82 (unchanged) |
| sink_88 | 23.5 | 23.5 (unchanged) |
| sink_83 | 19.0 | 19.0 (unchanged) |

**No gain on marginal sinks**, despite effective outlet compressor lifting. Global residual unchanged at 23.5 m³/s.

### Scientific verdict - the true bottleneck is no longer the compressor

The hard coupling definitively resolves the mechanistic issue of Phase III (transmission ratio → pressure outlet). It reveals that **marginal sinks of 582 are not addressable by compressors**:

1. **sink_125** is fed by `source_25 → innode_396 → sink_125` (pipe_251 + pipe_250) - **no compressor nor control valve on this path**. `source_25` is not anchored (absent from `entry_transport_anchored_ids`). Its deficit (6.1 bar) is purely friction + unanchored feeder. No compressor can overcome it.
2. **sink_122** is anchored at ~70 bar (entry-transport anchor), lower bound 74 bar → deficit 4 bar structural **not closable by compressor** (the pressure anchor determines the cap).
3. **sink_108** (8.8 bar) and **sink_88/83** (23.5 + 19.0): compressor-free paths, friction-limited or topologically infeasible (sink_88/83, verdict Phase II).

Moreover, the outer-loop decision (`downstream_bounded_sinks`) suffers from a **topology bug**: each compressor declares **all** downstream sinks (the BFS traverses the entire connected graph instead of following actual hydraulic reachability). The ratios are therefore boosted (1.08 → ~1.5) for deficits that compressors cannot alleviate, without affecting the concerned sinks. This is a diagnostic/topology bug (to be corrected in Phase V), not a hydraulic bug.

### Conclusion Phase IV

- **Tight coupling mechanism: SOLVED.** Properly implemented (reusable alias + pipe-specific factor), verified on a trivial network (P_out = r·P_in exact) and on 582 (5/5 compressors, outlets raised +6 to +40 bar). Baseline preserved. The Phase III blocker (soft model) is removed.
- **Historical diagnostics of Phase IV on `mild_618`.** Resolution stops at a residual of 23.5 m³/s. The categories below describe the initial assumptions, reexamined in Phase VIII.
  - **topologically infeasible** (no pressure source along the path): sink_88 (23.5), sink_83 (19.0);
  - **friction/anchor-limited** (path without compressor, feeder not anchored): sink_125 (6.1), sink_108 (8.8), sink_55 (2.8), sink_42/47/90 (minor);
  - **anchor-pinned** (anchor pressure below the lower bound): sink_122 (4.0).
- **NoVa lever for 582:** this is no longer the compressor ratio (transport head is already adequate, ≥ 70 bar at outlets), but rather **anchoring of unanchored entries** (source_25…), **control valve setpoints** (46 control valves define transport/distribution zones), and **nomination reduction** for friction-limited sinks.

Phase V (if continued): correct reachability `downstream_bounded_sinks` (real hydraulic BFS, not the entire graph), and study control valves as DOF (setpoint) rather than compressors for distribution sinks.

## Phase V - decision reachability + coupling independence (July 2026, implemented)

### Fix 1: reachability `downstream_bounded_sinks` (topological bug from Phase IV)

The BFS of `downstream_bounded_sinks` was **undirected** (traversing arcs `from→to` and `to←from`) and **passed through control valves**. From any compressor outlet, it traced upstream along the transport column and reached the entire connected graph →, including all sinks declared downstream of any compressor (bug Phase IV). Consequence: the outer-loop decision loop adjusted ratios for deficits that compressors could not alleviate.

Fix:
- BFS **directed** (follows `from → to`, in nominal flow direction toward sinks);
- `traversable_for_decision_reach` **excludes `ControlValve`** (a fixed pressure regulator sets the downstream pressure and decouples zones: a compressor upstream cannot lift a sink downstream of a control valve).

Unit tests: `downstream_bounded_sinks_blocked_by_control_valve`, `downstream_bounded_sinks_directional_not_undirected` (upstream sinks not reached), plus the existing test `do_not_cross_compressor` still passes.

### Fix 2: hard coupling independent of `shortpipe_merge`

The alias `ShortPipeAliasContext::from_network` gated everything (including the compressor coupling) behind `shortpipe_merge_boundaries_enabled()`. Without this flag, the alias was disabled BUT `hard_coupling_active` still removed compressor arcs from the flow graph → outlets **disconnected without coupling**, floating pressures with no physical meaning. Refactor: the alias is built if `shortpipe_merge OR hard_coupling` (the coupling works independently of the shortPipe fusion).

### Smoke result 582 (after fixes)

The outer-loop decision now finds **downstream deficits = 0 for the 5 compressors** (`defs=[]`, ratios unchanged at 1.080). This is the correct topological verdict: **no bounded sink lies within the directional pressure zone (without crossing a CV) of a compressor 582**. The decision loop does not bump anything - compressors are not the lever for marginal sinks.

The achieved ratio (1.487 for CS1) remains map-driven (cf. caveat Phase IV) and violates `pressureOutMax` (86 bar) - not corrected here (Phase VI).

### Verdict Phase V

The two fixes confirm and refine the Phase IV verdict:

- **No marginal sink on the 582 is fed by a compressor** (directional reachability + CV boundaries). sink_125 is fed by `source_25` (unanchored) via a pipe path without compressor or CV. sink_122 is anchored to ~70 bar. sink_108/88/83 are friction-limited without compressor.
- The outer-loop decision is now **correct and inactive** on 582 (no ratios to raise) - healthy behavior.
- The hard coupling is **robust** (functions without shortpipe_merge), but the map-driven ratio is not capped by `pressureOutMax` (physical limit) - **Phase VI**: cap the map-driven target by `pressureOutMax / P_in` (or add an inequality `P_out ≤ pressureOutMax` translated into an upper bound on master inlet `P_in ≤ pressureOutMax / r`).
- **NoVa lever 582 confirmed**: anchoring of unanchored entries, setpoints for 46 control valves, reduction of nominations. Not the compressor ratios.

## Phase VI: dynamic capping of the compressor ratio by `pressureOutMax / P_in`

### Problem

The hard coupling (Phase IV) enforces `P_out = r · P_in` exactly, but the `r` used originated from the `.cs` map via `apply_map_ratios_after_continuation_step` **without being bounded by the outlet physical limit `pressureOutMax`** (`.net`). Result: CS1 took `r = 1.487` (target map) with `P_in = 79 bar` → `P_out = 117.58 bar > pressureOutMax = 86 bar`. Physical violation, validated by the hard-coupling report (`outlet_limit_excess_bar = 31.6 bar`).

### Approach adopted (option 1 of the framework)

**Dynamic cap of the target map** by `pressureOutMax / P_in` (literature NoVa: variable decision ratio = bounded by `[1, pressureOutMax/P_in]`, Mak et al. / ZIB GasLib). For a hard coupling `P_out = r·P_in`, the constraint `P_out ≤ pressureOutMax` is rewritten as `r ≤ pressureOutMax / P_in`. The cap is re-evaluated at each continuation step (`apply_map_ratios_after_continuation_step` reads the `P_in` solved from the previous step), thus it automatically tightens as `P_in` increases.

The option 2 (inequality `P_out ≤ pressureOutMax` translated into an upper bound `P_in ≤ pressureOutMax/r` on the master inlet, via the dual Q+P machinery `PressureBoundContext`) is more general but more invasive (active-set on master node, circularity `r↔P_in`). It remains available if the fix point proves insufficient to counteract the drift of `P_in` between time steps - not observed on 582.

### Implementation

- New field `EquipmentSpec::compressor_pressure_out_max_bar: Option<f64>` (absolute bar), populated since `pressureOutMax` from `.net` (`back/src/gaslib/parser.rs`).
- Helper `dynamic_outlet_pressure_cap_ratio(pipe, p_in_bar)`: returns `pressureOutMax / P_in` clamped to `[1, 5]`, or `None` if the limit is not defined or `P_in` is unresolved (≤1 bar). Clamping occurs **only on a valid physical measurement**, never on an assumed operating regime (the fallback `map_inlet_pressure_bar` 40/1.01 bar is ignored for clamping).
- `apply_compressor_map_updates` and `apply_compressor_decision_updates`: `pressure_cap = min(cap_statique_.net, cap_dynamique)` applied to the target map AND to `RatioUpdateContext.pressure_cap_ratio` (thus to the guard clamp).
- Extended hard-coupling ratio: `pressure_out_max_bar`, `dynamic_cap_ratio`, `outlet_limit_excess_bar` (`back/src/bin/compressor_diag.rs`).
- Unit tests: `dynamic_outlet_cap_none_without_limit`, `dynamic_outlet_cap_none_for_unresolved_p_in`, `dynamic_outlet_cap_caps_map_target_to_pressure_out_max` (checks `cap·P_in ≤ pressureOutMax`). Test parser: `compressor_pressure_out_max_bar` populated for 582.

### Smoke result 582 (`phase-iv-hard-coupling-smoke`)

| CS | P_in (bar) | P_out (bar) | pressureOutMax (bar) | dyn_cap | excess (bar) |
|----|-----------|-------------|----------------------|---------|--------------|
| CS1 | 71.79 | 77.53 | 86.01 | 1.198 | **0.0** |
| CS2 | 68.98 | 74.50 | 86.01 | 1.247 | **0.0** |
| CS3 | 68.56 | 74.04 | 86.01 | 1.255 | **0.0** |
| CS4 | 67.24 | 72.62 | 84.00 | 1.249 | **0.0** |
| CS5 | 66.84 | 72.18 | 84.11 | 1.259 | **0.0** |

**No violation of `pressureOutMax`** (excess = 0 everywhere). P_out CS1 drops from 117.58 to 77.53 bar. The achieved ratio reaches 1.08 (nominal): the target map (1.487) is now capped by `dyn_cap ≈ 1.20`, so the map-update no longer drives the ratio into a physically unreachable zone. Residual unchanged (23.496 vs 23.495) - no regression.

### Verdict Phase VI

- The tight coupling now produces **physically valid outlet pressures** (`P_out ≤ pressureOutMax` for the 5 compressors).
- The NoVa 582 verdict remains unchanged: marginal sinks (sink_88/83/108) remain infeasible and **not addressable by compressor** (Phase V). Phase VI corrects the physical consistency of the compressor model, not the feasibility of the nomination.
- **NoVa 582 lever unchanged:** anchor entries, setpoints CV, reduction of nominal values.

## Phase VII - NoVa controls for Q=0 inlets, control valve setpoints and diagnostics (July 2026)

### Objective

After closing Phases II–VI (compressor = lever removed), implement the three business levers identified for mild_618:

1. **Anchor previously unanchored inlets** (`source_25` to Q=0 but structurally for `sink_125`).
2. **Control valves as DOF** (23 CV in GasLib-582, not 46 - corrected document number).
3. **Nomination reduction** (out of scope code here: v18 `contract_flow_relaxed` existing).

### Implementation

| Component | Detail |
|-----------|--------|
| Parser | `control_valve_pressure_out_max_bar` + `regulator_delta_p_min_bar` from `pressureOutMax` / `pressureLossIn+Out` |
| Flags | `GAZFLOW_ENTRY_ZERO_FLOW_ANCHOR`, `GAZFLOW_CONTROL_VALVE_AS_REGULATOR`, `GAZFLOW_CONTROL_VALVE_DECISION_VARIABLES` |
| Regulator | `ControlValve` included in `regulator_edge_from_pipe` + Newton coupling (as pressure regulator) |
| Decision | `control_valve_loop.rs`: directed downstream BFS (reuses `downstream_bounded_sinks_from`), bump setpoint `P_aval` towards `min(sp + déficit, pressureOutMax)` |
| **Selective activation** | No global initialization at `0.85·p_out_max` on the 23 CV (over-constrained → residual ~3×10⁶). Only CVs with downstream sinks in deficit receive a setpoint and become active regulators. |
| Diagnostic | `control_valve_decision_report` in `compressor_diag`; `entry_transport_anchored_ids_for_network` includes `source_25` if zero-flow anchor |

### Smoke result 582 (`phase-vii-cv-setpoint-smoke`)

| Metric | Phase VI (hard-coupling) | Phase VII (CV + zero-flow anchor) |
|------------|--------------------------|-----------------------------------|
| Residual | 23.496 | **23.378** (≈ unchanged) |
| `source_25` anchored | no | **yes** (70 bar) |
| CVs updated (decision) | - | **3 / 23** (CV_7, CV_8, CV_16) |
| sink_108 shortfall | 8.83 bar | **7.61 bar** (slight gain) |
| sink_88 / sink_83 | 23.5 / 19.0 | **23.4 / 19.0** (unchanged) |
| sink_122 | 4.05 | **4.01** (anchor-pinned, unchanged) |

Initial attempt (23 CV regulators set at `0.85·pressureOutMax` from the outset): **numerical failure** (residual ~3×10⁶, 103 violations of P). Retained: selective activation driven by downstream deficit.

### Verdict Phase VII

- **Infrastructure NoVa CV: in place** (parse, flags, outer-loop, diagnostic, parser tests 23 CV).
- **Anchoring `source_25`: activated** via `GAZFLOW_ENTRY_ZERO_FLOW_ANCHOR=1` - corrects omission of Q=0 from mild_618.
- **Sinks topologically infeasible** (`sink_88`, `sink_83`): **no CV or entry lever lifts them** (no pressure source on the path, confirmed upstream trace).
- **sink_108**: slight gain (−1.2 bar shortfall) via 3 CV - weak signal, no convergence of NoVa.
- **Reduction of nomination**: remains the ultimate lever for friction-limited sinks; no new automation (v18 benchmark opt-in unchanged).
- **Next iteration (Phase VII-bis, optional)**: CV setpoint as **continuous variable** with soft penalty (no hard slack); capacity study `max feasible Q` by sink (Pfetsch / ZIB NoVa).

## Phase VII-bis - soft CV setpoint + sink capacity study (July 2026)

### Objective

1. Replace the **hard regulator coupling** on control valves with a **Newton penalty** `P_aval ≥ setpoint` (same mechanism as pressure envelopes scenario).
2. Quantify the **maximum feasible flow** by marginal sink by bisection on the nomination fraction (Pfetsch / ZIB NoVa approach).

### Implementation

| Component | Detail |
|-----------|--------|
| Flags | `GAZFLOW_CONTROL_VALVE_SOFT_SETPOINT`, `GAZFLOW_NOVA_SINK_CAPACITY_STUDY`, `GAZFLOW_CONTROL_VALVE_SOFT_PENALTY_WEIGHT` |
| Newton | `PressureBoundContext::merge_cv_soft_setpoints`: lower bound `P_to ≥ regulator_setpoint_bar` of active CVs; exclusion of CVs from `collect_active_regulator_nodes` and `regulator.rs` in soft mode |
| Capacity | `nova_capacity.rs` uses bisection with `GAZFLOW_NOVA_CAPACITY_BISECTION_STEPS` (default 8) on 5 probes (`sink_88`, `sink_83`, `sink_108`, `sink_125`, `sink_122`). Feasible if the residual ≤ tolerance×factor AND `P_sink ≥ pressure_lower` |
| Diagnostic | `sink_capacity_report` in `compressor_diag`; benchmark tags `phase-vii-bis-smoke` (soft setpoint only) and `phase-vii-bis-capacity` (+ capacity study) |

### Bench

```bash
./scripts/bench-gaslib-582.sh phase-vii-bis-smoke      # soft setpoint only (~2 min)
./scripts/bench-gaslib-582.sh phase-vii-bis-capacity    # + maximum Q study per sink (sequential, ~20-40 min)
```

Flags inherited from Phase VII: `ENTRY_ZERO_FLOW_ANCHOR`, `CONTROL_VALVE_AS_REGULATOR`, `CONTROL_VALVE_DECISION_VARIABLES` + soft setpoint + (optional) capacity study.

### Smoke result 582 (`phase-vii-bis-smoke`, soft setpoint only)

| Metric | Phase VII (CV decision, hard slack) | Phase VII-bis (soft setpoint) |
|------------|-------------------------------------|-------------------------------|
| Residual | 23.378 | **61.892** (inflated by penalty) |
| sink_88 shortfall | 23.38 bar | **23.38** (unchanged) |
| sink_83 shortfall | 19.0 | **19.0** (unchanged) |
| sink_108 shortfall | 7.61 | **7.59** (unchanged) |
| sink_122 shortfall | 4.01 | **4.01** (unchanged) |

### Verdict Phase VII-bis

- **Soft setpoint = neutral towards pressure deficits**: no sink is relieved. The CV setpoints fixed by the decision loop from Phase VII (`0.85·pressureOutMax` on the 3 active CVs) are **unattainable** due to the available upstream pressure (sink_108 `max_up=10.09 bar` for a setpoint of ~13.6 bar), so the soft penalty adds a non-zero term `weight × shortfall` to the residual without altering the physical model.
- **Residual 23.4 → 61.9**: artifact of the penalized residual (classical penalty method). The status remains `contract_violation` (infeasible) in both cases; only physical deficits are informative.
- **Confirmation of NoVa verdict 582**: the deficits mild_618 are **topological / friction-limited**, not limited by the regulator setpoint. No CV lever (either from Phase VII or soft Phase VII-bis) restores feasibility.
- **Capacity study `max feasible Q`** (tag `phase-vii-bis-capacity`, sequential): quantifies the maximum flow rate achievable by the marginal sink via bisection. Criterion =: sink pressure at sink ≥, contractual bound scenario (read from the network after `network_with_scenario_boundaries`, not the floor `.net`), with a divergence safeguard on residual.

#### Result `phase-vii-bis-capacity` (1 bisection step, contractual bound corrected)

| Sink | nominal Q (m³/s) | max feasible Q | feasible fraction | shortfall at max (bar) | Verdict |
|------|------------------|----------------|-------------------|-----------------------|---------|
| sink_88 | 7.18 | 0.0 | **0.00** | 23.38 | infeasible (max_up 2.64 < 26.01) |
| sink_83 | 3.99 | 0.0 | **0.00** | 19.00 | infeasible (max_up 5.78 < 21.01) |
| sink_108 | 5.45 | 0.0 | **0.00** | 7.61 | infeasible (max_up 10.09 < 16.01) |
| sink_125 | 7.96 | 7.96 | **1.00** | 0.00 | **feasible** (fed via anchoring source_25) |
| sink_122 | 10.43 | 0.0 | **0.00** | 4.01 | infeasible (anchor-pinned 70 < 74.01) |

NoVa reading: **sink_125 is not a problematic sink** (capacity 100% thanks to anchoring `source_25` Q=0 from Phase VII). The other 4 sinks have **zero capacity**: the upstream reachable pressure (max_up) is below the contractual bound **even at zero flow**-feasibility is thus not a question of nomination volume but of pressure reachability, directly confirming the topological verdict from Phase V.

### Implementation note (parallelism)

The capacity study cannot run in parallel via `rayon::par_iter` or `std::thread::scope`. The Newton solver uses the **global** Rayon pool internally. Concurrent solves saturate the pool and cause a **deadlock** as threads wait for the same pool with 0 % CPU usage. The chosen approach runs solves **sequentially**, one at a time. The study remains opt-in via its dedicated tag.

---

## Synthesis (July 2026, post Phase VII-bis)

### Overview of Phases I → VII-bis

| Phase | Lever explored | Result on mild_618 |
|-------|----------------|-----------------------|
| I-bis / I-c | Pressure envelopes scenario + dual contract Q+P | Active contractual framework; reveals P violations |
| II | shortPipe merging and inlet anchoring at transmission pressure | Corrects the shortPipe alias and flags sink_88/83 as infeasible |
| III | Compressors as decision variables | Not the blocker (soft compressor model excluded) |
| IV | Hard compressor coupling `P_out = r·P_in` | Improves compressor physics, does not restore feasibility |
| V | Directional decision reachability + CV-boundary | Topological verdict: sink_88/83 not addressable by compressor |
| VI | Dynamic ratio cap using `pressureOutMax / P_in` | No remaining outlet violations; verdict NoVa unchanged |
| VII | Entries Q=0 (source_25) + CV setpoint (decision loop) | sink_125 fixed (capacity 100%); sink_108 slight gain; sink_88/83 unchanged |
| VII-bis | CV setpoint flexible (Newton penalty) + capacity study | Soft setpoint neutral; capacity = 0 for 4/5 sinks (pressure reachability) |

### Historical diagnostics of phase VII-bis

The values reported below for `nomination_mild_618` come from the non-converged calculation under multiple anchors. Phase VIII re-examines their interpretation.

- **sink_88** (need 26.01 bar, max_up 2.64): no pressure source along the path. Capacity = 0.
- **sink_83** (need 21.01, max_up 5.78) yields the same result. Capacity = 0.
- **sink_108** (need 16.01, max_up 10.09) is reachable but has insufficient pressure. Capacity = 0.
- **sink_122** (need 74.01, max_up 70.0): anchored by source_10. Capacity = 0.
- **sink_125** (need 2.01, fed via source_25): **feasible** (capacity 100%) thanks to anchor Q=0 in Phase VII.

For the 4 infeasible sinks, the attainable upstream pressure falls below the contractual bound **even at zero flow**. Feasibility therefore depends on **whether the required pressure can be reached**, regardless of nomination volume. None of the solver options explored (hard or soft compressor constraints, hard or soft CV setpoints, anchoring at entries) restores feasibility.

### NoVa levers exhausted on the solver side

| Option | Status |
|--------|--------|
| Compressors (map, decision, hard/soft coupling, ratio cap) | Exhausted (Phases III–VI) - not the blocking factor |
| Control valve setpoints (hard decision loop) | Exhausted (Phase VII) - sink_125 fixed, all else unchanged |
| Soft control valve setpoints (Newton penalty) | Exhausted (Phase VII-bis) - neutral |
| Inlet anchoring (transport + zero-flow) | Exhausted (Phases II/VII) - source_25 anchored |
| Study of maximum capacity Q | Completed (Phase VII-bis) - capacity = 0 for 4 of 5 sinks |

### The only remaining NoVa lever

The reduction of nominal rating had been considered based on non-converged states. Phase VIII re-evaluates this conclusion based on sensitivity to pressure anchors.

### Has the plan been completed?

**Yes.** The diagnostic plan NoVa GasLib-582 (Phases I → VII-bis) is closed:

1. The solver is **reliable** on 582 (compressor hard capped, CV setpoint, pressure anchors entry) - the physics is consistent.
2. The solver indicated a pressure deficit for `mild_618` under the anchoring conditions of this test. Phase VIII re-examines this finding.
3. The problematic sinks are **identified and quantified** (capacity study).
4. No additional solver lever is expected - the sequence is operational.

> Phase VIII attributes the observed deficit to the anchoring conditions. These tests document the
> behavior of the previous solver and its settings on this case.

### Possible follow-up (outside the solver plan, if requested)

- **Reduced nomination scenario**: benchmark of a truncated nomination on the 4 sinks deemed infeasible to validate feasibility restoration (the business lever).
- **Additional supply path study**: network sensitivity analysis (adding a pressure source along the sink_88/83 paths) - falls under network planning, not current solver functionality.
- **Transposition**: replay the Phase I-VII-bis pipeline on other nominations 582 or other GasLib datasets to confirm the generality of the verdict.

None of these sequences fall within the scope of the present solver diagnostic; they are noted for future reference.

---

## Phase VIII - retracting the infeasibility verdict (July 2026)

### Motivation

Phases II to VII-bis concluded that sink_88/83/108 are "topologically infeasible" with "capacity = 0 even at zero flow" and "no pressure source along the path". A scientific reevaluation against the ZIB methodology (Pfetsch et al., ZIB-Report 12-41) identified two issues: (a) a local solver cannot prove infeasibility, (b) the "capacity = 0 at zero flow" was based on a non-converged state with conflicting pressure anchors. Phase VIII verifies actual reachability.

### Test 1 - static topological reachability

`scripts/trace_sink_reachability.py` builds the graph of conductive arcs (pipes, shortPipes, resistors, open valves, passive control valves, compressors in bypass) and computes source → sink reachability (without solver, without friction):

| Sink | Source reachable | pressureMax source (bar) | Hops | Pipes traversed |
|------|------------------|--------------------------|------|---------------|
| sink_88  | source_14 | 86 | 49 | CV_17, CV_7 |
| sink_83  | source_14 | 86 | 35 | CV_7 |
| sink_108 | source_14 | 86 | 22 | CV_16, CV_7 |
| sink_125 | source_13 | 86 | 1  | (shortPipe direct) |
| sink_122 | source_10 | 85 | 1  | (shortPipe direct) |

**All marginal sinks are topologically connected to a high-pressure source.** The verdict "no pressure source on the path" (sink_88/83) is false.

### Test 2 - zero flow reachability probe, single anchor

`compressor_diag` with `GAZFLOW_REACHABILITY_PROBE=1`, `GAZFLOW_REACHABILITY_ANCHOR_SOURCES=source_14`, zero demand, passive CVs. Single anchor proper (no slack, no multiple anchors in conflict) → at zero flow, zero friction, pressure at each connected node = anchor pressure.

| Node | P (bar) | Contractual lower bound (bar) |
|------|---------|------------------------------|
| sink_88  | 86.10 | 26.01 |
| sink_83  | 86.36 | 21.01 |
| sink_108 | 86.04 | 16.01 |
| innode_379 (downstream of CV_17) | 85.93 | - |
| innode_351 (downstream of CV_7)  | 86.01 | - |
| source_14 | 86.01 (fixed) | - |

**Passive control valves pass pressure (ΔP ≈ 0 at zero flow).** sink_88/83/108 reach ~86 bar, significantly above their lower bounds. The "capacity = 0 even at zero flow" from previous stages was an artifact of multiple conflicting anchors (slack 51 + sources 70-121 + hubs) read from a non-converged state.

### Test 3 - sensitivity to anchoring of entries

`GAZFLOW_ENTRY_ANCHOR_USE_PRESSURE_MAX=1` anchors each source to its `pressureMax` `.net` (51-121 bar) instead of a uniform 70 bar. Result (smoke, full nomination, non-converged but directional): sink_122 = 85.01 bar (requirement 74) and sink_125 = 86.01 bar (requirement 41) become feasible. The previous infeasibility of these two sinks was an artifact of the uniform anchoring at 70 bar (sink_122 requirement of 74 > anchor pressure of 70).

### Root cause of the diagnostic error

The capacity study (Phase VII-bis) simultaneously fixed multiple pressure nodes to incompatible values (slack sink_109 at 51 bar, all sources at 70 bar, hub scenario) and interpreted the low-pressure iterations of a non-converged Newton solver as a reachability limit. With a single consistent anchor, pressure propagates correctly through passive CVs.

### Corrected scientific verdict

- **Feasibility at zero flow**: demonstrated (all sinks reach their floor with margin).
- **Feasibility under the full nomination (≈256 m³/s to sink_109)** remains an **open question**. Friction at full load + active device settings (compressors, CV setpoints) determine feasibility. Resolving this requires a NoVa solver that treats entry pressures, compressor ratios and CV setpoints as bounded variables. A definitive verdict requires a **global** solver (SCIP/Couenne/BARON). Failure of the local GazFlow solver to converge at full load **does not** prove infeasibility (Pfetsch et al., ZIB-12-41).
- **Retraction**: the formulations "proof of infeasibility", "real topological infeasibility", "hydraulically unpowered", "capacity = 0 even at zero flow" in phases II–VII-bis should be interpreted as modeling/anchoring artifacts, not as properties of the network.

### Artefacts

- `back/582-reach-zero.json`, `back/582-reach-s14.json`, `back/582-reach-smoke.json` (probes).
- `scripts/trace_sink_reachability.py` (static reachability).
- Flags: `GAZFLOW_REACHABILITY_PROBE`, `GAZFLOW_REACHABILITY_ANCHOR_SOURCES`, `GAZFLOW_ENTRY_ANCHOR_USE_PRESSURE_MAX`.

### Recommended next step

A bounded local **NoVa solver** (`GAZFLOW_NOVA_FEASIBILITY=1`) has been implemented (Phase VIII, `equations.md` §4.8): floating entry pressures at bounds `.net`, compressor ratios and CV setpoints as decision variables, pressure bounds via penalty Newton, verdicts `Feasible` / `BoundViolation` / `NotSolvedLocal` (never "infeasible"). On `mild_618` it returns `NotSolvedLocal` (the basic Newton method does not converge on this non-convex NLP problem) - the honest response.

## Phase VIII-bis. Pyomo/IPOPT test on the old law (July 2026)

The Pyomo model (`scripts/nova/nova_pyomo.py`) reads the GasLib files and uses the pipe resistance law predating 0.2.0 with a fixed effective density of 50 kg/m³. IPOPT has found a solution at the nominal load of 255.6 Nm³/s toward `sink_109` on this model. The log reports a maximum violation of `2.6e-12` on the constraints, a maximum mass slack of `3.4e-7 Nm³/s`, and no boundary violations on this model. The solution has been recovered in five runs with `OMP_NUM_THREADS=1`. Log `scripts/nova/results/mild_618_ipopt_FEASIBLE.log`.

The feasibility under the corrected pipe law in 0.2.0 remains undetermined. The A-C9 audit also highlights modeling discrepancies regarding resistances, compressors, and regulating valves. [Scientific Audit](../../../science/audit-2026-12.md#1-critical-observations)
