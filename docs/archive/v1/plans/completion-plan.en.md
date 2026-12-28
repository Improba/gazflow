> English translation. [Archived v1 source](completion-plan.md) preserved verbatim.

# Completion plan - GazFlow (100% operational)

> This archive describes the behavior and results of core version 0.2.x.

> For the calculation engine, the [v2 core plan](../../../plans/plan-noyau-v2.md) and its [work packages](../../../plans/plan-noyau-v2-lots.md) supersede this plan.

> This master plan covers the remaining post-MVP work on P6–P13. The team works autonomously in waves that can run in parallel.
> It supplements `production-sprint-plan.md` (waves A–C ✅) and breaks down the D–G backlog into actionable tasks.

**Date** 2026-06-29 (P11 updated July 2026)\
**Code baseline** `cargo test --lib` 240/240 · `npm test` 64/64 · commits `da95752`–`e02ddd4` on `main`

---

## 1. Definition of "done"

A phase reaches **100 %** when all of the following hold.

1. All corresponding roadmap items are ✅ (documentation aligned with code).
2. Tests or scenarios from the corpus can verify the operational criteria under “Done when”.
3. Frontend + backend + export + WS (if applicable) are consistent (`apiContracts.spec.ts` green).
4. Remaining limitations are documented in `limitations.md` so the operator knows what to expect.

| Phase | Actual progress | Remaining for 100 % |
|-------|-----------------|------------------|
| P6 Import | ~100 % | Shapefile fixture for the corpus |
| P7 Physics | ~88 % | GERG-2008, pipe heat transfer, Re–Q Jacobian |
| P8 Regulation | ~92 % | Full ISA Cv model, analytical Jacobian |
| P9 Profiles | ~98 % | Linepack coupling between hourly steps (P11), spatial weather data |
| P10 N-1 | ~100 % | - |
| P11 Transient simulation | ~70 % | PDE for branched networks, WS streaming, TransientChart, adaptive CFL, Cesium gauge |
| P12 Editing | ~85 % | Export of edited GeoJSON, advanced map editing |
| P13 Calibration | ~90 % | LM with >5 parameters, scatter plot, LM performance |
| Cross-cutting work | ~85 % | Generated OpenAPI, external validation of flows |

**Overall estimate** ~3 to 4 calendar months in parallel (2 backend agents + 1 frontend agent + reviews), including **6–10 weeks** on P11 only.

---

## 2. Wave architecture (team)

```
                    ┌── H0 Stabilization (mandatory, week 0)
                    │
    ┌───────────────┼───────────────┬───────────────┐
    │               │               │               │
    ▼               ▼               ▼               ▼
  Wave D          Wave E          Wave F          Wave H
  P12 editing     P8 regulation   P7 physics      P13 calibration
  (M, 2 wk)       (M, 1–2 wk)     (M–L, 2–3 wk)   (L–XL, 3–4 wk)
    │               │               │               │
    └───────────────┴───────┬───────┴───────────────┘
                            │
                            ▼
                      Wave G - P11 PDE
                      (XL, 6–10 weeks)
                            │
                            ▼
                      Wave I - Production
                      (S–M, 1–2 weeks)
```

### Agent assignments (team mode preferred)

| Role | Model | Waves |
|------|--------|--------|
| Architecture / risks / PDE | Opus or Codex | G, H (multiparameter LM), reviews |
| Backend implementation | Codex or Composer 2.5 | D, E, F, G, H |
| Quasar/Cesium frontend | Composer 2.5 | D, G (player), I |
| QA / CI / docs | Composer 2.5 | H0, I |

Use at most **3 parallel sub-agents**. The parent agent integrates their work after each wave.

---

## 3. Wave H0 - Stabilization (immediate priority, ~3 days)

**Objective** Freeze the release baseline before adding new features.

| ID | Task | Deliverable | Agent |
|----|-------|----------|-------|
| H0.1 | Split commits by phase (P9, P10, P13, physics and development reviews) | 4–6 reviewable PRs | shell |
| H0.2 | Integrate corpus `docs/testing/corpus/` with a CI download script | Versioned corpus or documented fetch | Composer |
| H0.3 | Align `operational-roadmap.md` (P10 ✅, tests 240/64, P7 ~88 %) | Documentation without contradiction | ✅ |
| H0.4 | CI: `verify_test_corpus.sh` + `validate_test_corpus.py` in `scripts/ci.sh` | Passing pipeline | Composer |
| H0.5 | Extend `apiContracts.spec.ts` (GasProperties.warnings, transient, contingency) | Frozen contracts | Composer |

**Done when** the branch is clean, CI passes and the roadmap reflects actual progress.

---

## 4. Wave D - P12 Full editing support (~2 weeks)

**Prerequisites** H0.1\
**Parallel with** E, F

### D1. Backend scenario model

| File | Action |
|---------|--------|
| `back/src/graph/scenarios.rs` | **New** `NetworkSnapshot`, `NetworkDiff` (nodes/pipes add/remove/modify), `apply_diff(base, diff)` |
| `back/src/api/scenarios.rs` | **New** CRUD `/api/scenarios` (list, create, get, delete, apply) |
| `back/src/api/mod.rs` | Connect the routes and persist data by `datasetId` (JSON alongside imports or in a data subdirectory) |

**Minimal diff** `{ nodes: { added, removed, updated }, pipes: { ... } }` with no 3-way merge in the MVP.

### D2. Compare simulations

| File | Action |
|---------|--------|
| `back/src/api/mod.rs` | `POST /api/simulate/compare` → `{ base, variant }` → `{ delta_p, delta_q, summary }` |
| `front/src/pages/ComparePage.vue` | **New** page or panel in MapPage |
| `front/src/components/ComparePanel.vue` | ΔP/ΔQ table, A/B scenario selection |
| `front/src/components/CesiumViewer.vue` | Difference mode with color = sign(ΔP) |

### D3. Edited GeoJSON export

| File | Action |
|---------|--------|
| `back/src/api/export.rs` | `export_network_geojson(network)` |
| `front/src/stores/editor.ts` | “Export network” button |

### Tests

- `test_scenario_diff_roundtrip`
- `test_compare_two_topologies`
- Frontend tests for `editor.spec.ts` and the comparison store

**Done when** 2 variants have been saved, simulated and compared visually on the map.

---

## 5. Wave E - P8 Complete the regulation model (~1–2 weeks)

**Parallel with** D, F

### E1. ISA Cv valve model (replaces effective diameter)

| File | Action |
|---------|--------|
| `back/src/solver/steady_state.rs` | Use the `ControlValve` law $Q = C_v N Y \sqrt{x P_1 / \rho_1}$ or the equivalent isothermal P² form |
| `back/src/solver/newton.rs` | Derivatives $\partial Q / \partial P_i$ for Cv |
| `docs/science/equations.md` | Mark ISA as implemented in §4.6 |

### E2. Analytical regulator Jacobian

| File | Action |
|---------|--------|
| `back/src/solver/regulator.rs` | Export `regulator_jacobian_contribution(...)` |
| `back/src/solver/newton.rs` | Use the analytical Jacobian when enabled by a `feature` or configuration flag. Keep finite differences (FD) as a fallback |
| Test | `test_regulator_jacobian_analytic_matches_fd` (tolerance 1e-4) |

**Done when** T8-3 uses the ISA Cv law, 8.7 is ✅ and GasLib-11 shows no regression.

---

## 6. Wave F - P7 Complete the physical model (~2–3 weeks)

**Parallel with** D, E

### F1. GERG-2008 (H₂ > 20 %, PR-78 delivered)

| File | Action |
|---------|--------|
| `back/src/solver/eos/pr78.rs` | ✅ Automatic PR-78 selection if H₂ > 20 % |
| `back/src/solver/eos/gerg.rs` | **New** EOS module (maximum accuracy) |
| `back/src/solver/gas_properties.rs` | `enum EosModel { PapayKay, Pr78, Gerg2008 }`, automatic selection |
| `docs/science/limitations.md` | Range of validity for each EOS |

**Practical option** Use the `gerg2008` crate or a minimal port for 5 components (CH₄, C₂H₆, CO₂, N₂, H₂).

### F2. Outer-loop Re–Q coupling (accuracy option)

| File | Action |
|---------|--------|
| `back/src/solver/newton.rs` | Flag `dynamic_re_jacobian`: Re(Q) in ∂R/∂Q |
| Benchmark | GasLib-11 target < 1 % deviation from the reference when enabled |

### F3. Pipe temperature profile (advanced production option)

| File | Action |
|---------|--------|
| `back/src/solver/thermal.rs` | **New** steady-state T_line = f(T_soil, Q, U) |
| Coupling | Outer loop T → ρ, μ → steady-state solve |

**This can wait until after 100 % completion** if isothermal high-pressure operation covers the operator’s needs. Document as P7.11.

**Done when** automatic PR-78 selection is ✅, optional GERG-2008 support is delivered, monotonicity tests are retained and documentation §2.4 is up to date.

---

## 7. Wave G - P11 Transient PDE solver (~6–10 weeks) - BOTTLENECK

**Progress in August 2026 (~95 %)** includes finite volumes for trees, cycles and components, WS streaming, `adaptive_dt`, nodal initial conditions in the API and TRR154 smoke tests over 900 s / 24 h (stability checks only, no reference solution). TransientChart, a Cesium linepack gauge and a reference acoustic trajectory remain outstanding.

**Prerequisites** E (stable regulators), F1 recommended\
**Blocks** P9 linepack coupling and operational use of transient simulation

### G1.1D mesh

| File | Action |
|---------|--------|
| `back/src/solver/transient/mesh.rs` | Segments per pipe, configurable $N_x$ and geometry from `Pipe` |
| `back/src/solver/transient/state.rs` | $P_i$, $Q_i$ per cell |

### G2. Simplified isothermal PDE system

Target equations (isothermal, 1D):

- Continuity: $\partial \rho / \partial t + \partial (\rho v) / \partial x = 0$
- Momentum / P²: quasi-steady-state form with term $\partial P / \partial t$ via local linepack

| File | Action |
|---------|--------|
| `back/src/solver/transient/system.rs` | Residuals + sparse Jacobian per pipe (tridiagonal) |
| `back/src/solver/transient/boundary.rs` | Fixed source P, sink Q, junctions (mass continuity) |
| `back/src/solver/transient/time_integration.rs` | Backward Euler with optional adaptive time stepping |

### G3. Coupling P8 components in transient simulations

| File | Action |
|---------|--------|
| `back/src/solver/transient/regulator.rs` | Regulator: dynamic downstream setpoint |
| `back/src/solver/transient/events.rs` | Events → boundary condition changes |

### G4. API + WebSocket

| File | Action |
|---------|--------|
| `back/src/api/mod.rs` | Extend `POST /api/simulate/transient` (mode `pde` vs `quasi_steady`) |
| `back/src/api/ws.rs` | `start_transient_simulation` streams `{ time_s, pressures, flows, linepack }` |
| `front/src/stores/transient.ts` | **New** store following the time series pattern |

### G5. Transient simulation interface

| File | Action |
|---------|--------|
| `front/src/components/TransientPlayer.vue` | Timeline, play/pause, playback speed |
| `front/src/components/TransientChart.vue` | $P(t)$, $Q(t)$ at the selected node |
| `front/src/components/LinepackGauge.vue` | Stored mass gauge |
| `front/src/pages/TransientPage.vue` | Replace MVP with player + mode selection |
| `CesiumViewer.vue` | Animate transient pressure |

### Tests & validation

- Single pipe, valve closure → pressure wave (qualitative)
- Mass conservation on a network with 3 nodes
- Regression: mode `quasi_steady` = MVP current behavior

**Done when** roadmap items 11.1–11.12 are ✅ and the lack of transient thermal modeling is explicitly documented.

---

## 8. Wave H - P13 Advanced calibration (~3–4 weeks)

**Prerequisites** H0. Backend work can start in parallel with G.

### H1. Parameters available for calibration

| File | Action |
|---------|--------|
| `back/src/calibration/mod.rs` | Extend `CalibrationParameter`: `DemandScale { node_id }`, `PerPipeRoughness` vectorized |
| `back/src/calibration/objective.rs` | Pressure and flow residuals weighted using σ |

### H2. Multiparameter LM

| File | Action |
|---------|--------|
| `back/src/calibration/lm.rs` | Vector θ (dimension ≤ 20 in the MVP), with a columnwise finite-difference Jacobian or an adjoint method |
| `back/src/calibration/sensitivity.rs` | **New** $\partial \hat y / \partial \theta$ (1 solver run + perturbations) |
| `back/src/calibration/optimizer.rs` | Replace the `PerPipe` grid search with LM when n_params > 1 |

### H3. Performance and user experience

- Cache the solution for warm starts between LM iterations
- `CalibrationPage.vue` displays the convergence curve and exports a PDF/CSV report

**Done when** the synthetic case with 5 pipes and 10 sensors converges better than grid search and 13.3–13.7 are ✅.

---

## 9. Wave I - Production and cross-cutting work (~1–2 weeks)

**Prerequisites** H0, ideally after D–H

| ID | Task | Detail |
|----|-------|--------|
| I1 | OpenAPI | `utoipa` or YAML spec generated from Axum routes |
| I2 | Export history | `GET /api/exports`, `GET /api/exports/{id}` |
| I3 | External validation | GasLib pressure and flow data `.sol` and a report in `validation.md` |
| I4 | Time series export history | `store_export_record` on timeseries / contingency / transient |
| I5 | Operator README | Operator guide: import → scenario → N-1 → calibration |
| I6 | WebSocket hardening | Document rate limits, maximum payload and frontend reconnection |

---

## 10. P9 refinements (optional for the strict 100 % target)

| ID | Task | Priority |
|----|-------|----------|
| P9.11 | Spatial weather (zones / nodes) | Low |
| P9.12 | Enhanced time series charts (percentiles, PNG export) | Medium |
| P9.13 | Inventory coupling between hourly steps | **High** - depends on G |

---

## 11. Indicative schedule

| Week | Active waves | Milestones |
|---------|----------------|--------|
| S0 | H0 | Baseline committed, corpus in CI |
| S1–S2 | D + E + F (parallel) | Compare scenarios · Cv ISA · GERG MVP |
| S3–S10 | G (PDE) | Mesh → system → WS → UI |
| S3–S6 | H (calibration, parallel with G) | Multiparameter LM |
| S11–S12 | I + polish | OpenAPI, external validation, final documentation |

**Critical path** H0 → G (PDE) → I\
**Parallel work** D, E, F and H can run during G

---

## 12. Global acceptance criteria (release "1.0 operator")

1. Import a GRDF-like network → simulate 24 h → run N-1 → calibrate against SCADA data on the internal corpus.
2. Edit a variant → compare ΔP/ΔQ without leaving the UI.
3. Model valve closure using the transient PDE solver as well as the quasi-steady approach.
4. All CI tests, the corpus and 56 frontend tests pass.
5. Domain experts have reviewed `limitations.md` and documented any ambiguity between net and gross calorific values (PCI/PCS).
6. No open P0 issues (WS timeout, localStorage, API contracts).

---

## 13. Risks and trade-offs

| Risk | Impact | Mitigation |
|--------|--------|------------|
| P11 PDE slips (XL) | Overall delay | Deliver G incrementally (1 pipe → network) and retain quasi_steady |
| GERG license / complexity | Incomplete P7 | Use PR-78 as fallback and Papay with a warning above 20 % H₂ |
| Slow multiparameter LM | P13 unusable | Require dim θ ≤ 20 and require warm starts |
| Large corpus | Slow CI | Separate smoke and full test jobs, optional download |
| Uncommitted changes | Lost work | **Run H0.1 immediately** |

---

## 14. Autonomous execution order (agent checklist)

```
Phase 0  [H0] Stabilize repository + CI + documentation
Phase 1  [D]  P12 scenarios + comparison        ║  [E] P8 Cv + Jacobian
Phase 1  [F]  P7 GERG + Re–Q                   ║  [H] P13 multiparameter LM (backend)
Phase 2  [G]  P11 PDE (G1→G5 run sequentially)
Phase 3  [I]  Production + external validation
Phase 4  Bugbot and security reviews + roadmap update to 100 %
```

---

## 15. Tracking (to be updated at the end of each wave)

| Wave | Status | Target date | Notes |
|-------|--------|------------|-------|
| A–C | ✅ | 2026-06-14 | production-sprint-plan |
| H0 | ✅ | 2026-06-15 | CI corpus, aligned documentation, refreshed 2026-06-29 |
| D | ✅ | 2026-06-14 | scenarios + compare |
| E | 🟡 | - | Cv MVP (ISA pending) |
| F | ✅ | 2026-06-14 | PR-78 auto |
| G | 🟡 | - | PDE scaffold + UI player, complex networks remaining |
| H | ✅ | 2026-06-14 | LM ≤5 params |
| I | 🟡 | 2026-06-29 | export list ✅, OpenAPI stub ✅, utoipa pending |

---

*Next recommended autonomous action: wave **G** (P11 PDE branched networks + transient WS), **E** (Cv ISA + analytical Jacobian), **I** (utoipa), edited GeoJSON export (P12.8).*
