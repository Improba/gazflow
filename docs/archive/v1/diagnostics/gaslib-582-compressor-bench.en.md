> English translation. [Archived v1 source](gaslib-582-compressor-bench.md) preserved verbatim.

# GasLib-582 - compressor benchmark (Phase I, June–July 2026)

> Core archive 0.2.x. The behaviors and results described correspond to this version.

Fixed protocol: `compressor_diag`, baseline network connected, CDF off, scenario `nomination_mild_618.scn`, preset `robust` (release).

## Definitions

| Term | Definition |
|-------|------------|
| **`residual`** | Max \|f_node\| over free Newton nodes = **nodal mass imbalance** at returned state (m³/s). |
| **`mass_balance`** (JSON) | Same quantity per node, with effective demands (**excluding slack nodes and boundaries where Q was dropped**). |
| **`nomination_mass_balance`** (JSON) | Balance using **nominal** demands from `.scn` to check consistency with the GasLib nomination. |
| **`boundary_nomination_slips`** (JSON) | Differences between nominal and achieved Q on `source_*`/`sink_*` (excluding slack and v18). |
| **Partial accept** | Newton outer loop returns the last state if `residual > tolerance` instead of failing. |
| **Intact reference nomination** | Without `contract_flow_relaxed`: the solver still enforces the Q values from mild_618. |

## Scientific summary (July 2026)

| Metric | Unchanged nomination (v17) | With heuristic v18 (Q removed) |
|------------|------------------------|----------------------------------|
| Effective residual | **2.045 m³/s** | **~2.000 m³/s** (single run, not revalidated after gate correction) |
| Nominal residual (`nomination_mass_balance`) | = effective residual | **>> 2** (violation of Q on softened boundaries) |
| Preset robust tolerance | 3×10⁻³ m³/s | Same |
| Strict convergence | No (partial acceptance) | Same |
| Worst node (v17) | `sink_24` (prescribed nominal Q of −4.96 m³/s) | `innode_402` after abandoning Q v18 |

**Conclusion Phase I**: the floor **~2 m³/s** is not a rounding artifact; it represents the mass imbalance scale at the partial accept state. A dozen free nodes simultaneously carry \|imbalance\| ≈ residual (a signature of a **non-converged** state, not independent local errors). v18 **alters the problem** (abandons Q on boundaries): the drop 2.045 → 2.000 is **not** a convergence toward the GasLib nomination.

Progression (**effective** residual, nomination unchanged unless otherwise noted)

```
8.2 → 5.0 (v4) → 3.0 (v13) → 2.045 (v14–v19, HEAD_JAC off)
```

v19 (Jacobian map→P² opt-in) : no gain; slightly worse (2.045, single run). This is **not** an enthalpic model: always MVP P² with coefficient from `had_to_pressure_ratio`.

Reference architecture: [gaslib-582-compressor-diagnosis.md](gaslib-582-compressor-diagnosis.en.md).

## Methodology and limitations

- **Manual runs** outside CI; duration ~15–25 min/run (582, release, refinement).
- **One repetition** per version documented - no confidence interval.
- **Minor non-determinism**: order of Q v18 abandonment depends on the mass balance post-solve.
- **July 2026 correction**: Q v18 abandonments are **reverted** if a pass does not improve the residual (aligned with anchor gate `innode_*`). The values v18 "2.000" originate from a version that retained relaxations without intermediate gain.

## Commands

```bash
# Reproducible benchmark (unchanged nomination by default)
./scripts/bench-gaslib-582.sh nominal

# Quick dual-contract smoke test (~5–8 min, no refinement passes)
./scripts/bench-gaslib-582.sh phase-ic-dual-contract-smoke

# Several tags in parallel (one build, N independent processes)
# Rule of thumb, jobs ≈ nproc/6 (each run uses ~6 Rayon threads)
./scripts/bench-gaslib-582-parallel.sh 3 phase-ic-dual-contract-smoke nominal phase-ibis-nominal-anchors

# Rerun without rebuilding
GAZFLOW_582_SKIP_BUILD=1 ./scripts/bench-gaslib-582.sh phase-ic-dual-contract
```

## Environment variables (Phase I)

| Variable | Role | Default |
|----------|------|--------|
| `GAZFLOW_COMPRESSOR_MAP_MODE` | `legacy` \| `measurement` \| `biquadratic` | - |
| `GAZFLOW_NEWTON_COMPRESSOR_MAP` | Map → coefficient P² coupled in-Newton (v17) | `1` in measurement |
| `GAZFLOW_NEWTON_COMPRESSOR_HEAD_JAC` | Implicit ∂(map coefficient)/∂Q and ∂/∂P_in (v19) | `0` |
| `GAZFLOW_COMPRESSOR_ENTHALPIC` | Map evaluated within Newton, relaxed cap on achieved ratio (v20, **opt-in**) | `0` |
| `GAZFLOW_COMPRESSOR_ENTHALPIC_OVERSHOOT` | Cap factor for maximum P_out/P_in relative to achieved pressure (v20) | `1.08` |
| `GAZFLOW_COMPRESSOR_ENERGY_CLOSURE` | H_map ↔ H_req closure within Newton (v21, **opt-in**) | `0` |
| `GAZFLOW_COMPRESSOR_ENERGY_EQUATION` | Equation H_map − H_req in Δ(P²) + T_out downstream (v22, **opt-in**) | `0` |
| `GAZFLOW_COMPRESSOR_ENERGY_PENALTY_WEIGHT` | Energy penalty weight v22 | `0.35` |
| `GAZFLOW_COMPRESSOR_DISCHARGE_T_OUT` | Isentropic discharge temperature for downstream ρ (v22, ON if energy_equation) | `0` |
| `GAZFLOW_COMPRESSOR_STRICT_NEWTON` | Disable partial accept outer loop | `0` |
| `GAZFLOW_CONTRACT_BOUNDARY_REFINEMENT` | Iteratively remove boundary Q constraints (v18, **opt-in**) | `0` |
| `GAZFLOW_RELAX_DUAL_PRESSURE_CONTRACTS` | Remove Q upfront (29 nodes mild_618) | `0` |
| `GAZFLOW_MASS_BALANCE_REFINEMENT_PASSES` | Post-solve anchor and contract refinement passes | `4` |
| `GAZFLOW_SCENARIO_PRESSURE_ENVELOPES` | Pressure envelopes from `.scn` at boundaries with Q≠0 (Phase I-bis, **opt-in**) | `0` |
| `GAZFLOW_SCENARIO_PRESSURE_IN_NEWTON` | Soft pressure penalty in Newton (with envelopes) | `0` |
| `GAZFLOW_SCENARIO_PRESSURE_CLAMP` | Clamp Newton line search (with in_newton) | `0` |
| `GAZFLOW_SCENARIO_PRESSURE_PENALTY_WEIGHT` | Soft penalty weight in-Newton (m³/s per bar) | `0.01` |
| `GAZFLOW_TRANSPORT_MINIMAL_ANCHORS` | Slack only, without hubs/junctions/spine (Phase I-bis, **opt-in**) | `0` |
| `GAZFLOW_SCENARIO_SHORTPIPE_COUPLED_ENVELOPES` | Propagate the pressure envelope to `source_*` via the coupled shortPipe | `0` |
| `GAZFLOW_SCENARIO_PRESSURE_FLOOR_ANCHOR` | Fix P at the scenario lower bound (Phase I-c bench, **opt-in**) | `0` |
| `GAZFLOW_SCENARIO_BOUNDARY_ACTIVE_ENVELOPES` | Dual Q+P contract with pressure envelopes in Newton and no partial acceptance on P violations (Phase I-c) | `0` |
| `GAZFLOW_SCENARIO_BOUNDARY_PARTIAL_ACCEPT` | Allow partial accept despite P violation when dual contract active | `0` |
| `GAZFLOW_SCENARIO_SHORTPIPE_MERGE_BOUNDARIES` | Merge sink/source shortPipe into a single boundary (Phase II, automatic for dual contracts) | `0` |
| `GAZFLOW_CONTINUATION_SCALES` | Override continuation scales (e.g. `1.0` or `0.3,0.6,1.0`) | Preset default |
| `GAZFLOW_ENTRY_TRANSPORT_ANCHOR` | Anchors named entries in transport regime (P fixed, Q free). Decisive test for Phase II | `0` |
| `GAZFLOW_ENTRY_TRANSPORT_ANCHOR_BAR` | Inlet anchor pressure (bar) | `70` |
| `GAZFLOW_COMPRESSOR_R2_CAP_UNTIL_CONVERGED` | Ceiling on r²≤9 until convergence | `1` |
| `GAZFLOW_COMPRESSOR_OUTER_MAX_ITERS` | Outer iterations for ratio updates | 12 |
| `GAZFLOW_COMPRESSOR_RELAX` | Relaxation ω for ratio updates | 0.5 |

## JSON fields in `compressor_diag`

| Field | Description |
|-------|-------------|
| `residual` | Maximum \|f_node\| free nodes (≈ worst effective mass imbalance) |
| `mass_balance` | Balance using **effective** demands (`effective_solver_demands`) |
| `nomination_mass_balance` | Results with **nominal** demands `.scn` |
| `boundary_nomination_slips` | Q deviations on named boundaries (`node_id`, `nominal_q_m3s`, `slip_m3s`) |
| `contract_flow_relaxed` | Boundaries where the nominal Q was removed (v18) |
| `mass_balance_refinement_passes` | Post-solve refinement passes |
| `mass_balance_anchors` | Dynamically anchored inlet nodes |
| `compressor_stations[]` | `flow_m3s`, `ratio_max`, `map_target_ratio`, … |

Reference artifact with unchanged nomination `/tmp/582-v17.json` (residual 2.045 m³/s).

## Chronological progression (effective residual mild_618)

| v | Residual | Main change |
|---|--------|------------------|
| v4 | 5.0 | Outer loop safeguard and hybrid r² |
| v13 | 3.0 | balance hubs (`sink_2`, `sink_96`) |
| v14–v17 | **2.045** | junction/spine anchors ; in-Newton map (v17 without gain) |
| v18 | 2.045 → ~2.000* | Drop boundary Q constraints (*outside the nomination) |
| v19 | 2.045 | Optional head Jacobian, disabled by default |
| v20 | 2.159 | cap in-Newton softened (opt-in, no gain) |
| v21 | **2.045** | H_map ↔ H_req closure (opt-in, = baseline) |
| v22 | **2.045** | explicit H equation + T_out downstream (opt-in, = baseline) |
| I-bis | **2.159** / **2.045** | Envelope post-check, soft Newton penalty (w=0.01) = baseline + 11 pressure violations |
| I-c dual | **failure @ 69.3 m³/s** | `BOUNDARY_ACTIVE_ENVELOPES=1`; partial accept blocked; explicit `contract_violation` |
| I-c dual smoke | **contract_violation @ 69.3** | same without refinement; `boundary_pressure_supply` reveals upstream network 4–11 bar |
| II enthalpic smoke | **contract_violation @ 69.3** | `ENTHALPIC=1` : same result as dual contract, compressors `flow=0` |
| strict | **failure @ 3.0** | partial accept off; floor 2.045 = numerical artifact |

## Global interpretation

1. **Option 1 ratio**: `compressor_ratio_max` ← `.cs`; cap `.net` separate - validated.
2. **Pressure anchors (v13–v16)**: real gain 5 → 2.045 m³/s on intact nomination.
3. **Partial accept** masks the convergence failure. A cluster of ±2 m³/s across ~14 nodes = a global state that has not converged.
4. **v18**: numerical heuristic (abandon Q); no GasLib solution; report `nomination_mass_balance` and `boundary_nomination_slips`.
5. **v19–v22** : Jacobian / cap / closure H / explicit equation - floor **2.045** unchanged; v23 = compressor residual dedicated or off-MVP P² model.
6. **Phase I-bis** : Newton pressure envelopes from `.scn` and minimal anchoring, benchmark `./scripts/bench-gaslib-582.sh phase-ibis`.
7. **Phase I-c dual contract** : `./scripts/bench-gaslib-582.sh phase-ic-dual-contract` - active P inequalities in-Newton, honest criterion (no partial acceptance if P scenario violation).
8. **Next lever** : compressor energy balance or off-MVP P² model to lift the mass floor.

## Integration test

`test_solve_gaslib_582` (default `.scn`, smoke-test tolerance 0.3) : `GAZFLOW_ENABLE_LARGE_DATASET_TESTS=1`.
