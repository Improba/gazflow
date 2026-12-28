> English translation. [Archived v1 source](production-sprint-plan.md) preserved verbatim.

# Production sprint plan - GazFlow (June 2026)

> This archive describes the behavior and results of core version 0.2.x.

> For the calculation engine, the [v2 core plan](../../../plans/plan-noyau-v2.md) and its [work packages](../../../plans/plan-noyau-v2-lots.md) supersede this plan.

> Close the gaps between the MVP and production in parallel waves, without waiting for P11 PDE (XL, 6–10 weeks).

## Priorities

| Wave | Phases | Deliverables | Effort | Dependencies |
|-------|--------|-----------|--------|-------------|
| **A** | Finish P9 + cross-cutting work | Weather CSV, weekend profiles, persistent profiles, stable CI tests | S | - |
| **B** | Finish P10 | N-1 streaming over WS, map overlay for violations, multisheet Excel export | M | P9 optional |
| **C** | Finish P13 | Global 1-parameter LM, SCADA residual map, expanded report | M | - |
| **D** | P12 | Topological scenario diffs, compare ΔP/ΔQ, export edited GeoJSON | M | P6 |
| **E** | P8 | Complete Cv ISA, analytical Jacobian for regulator | M | Partial P7 |
| **F** | P7 | Validate ΔP for H₂, model pipe temperature profiles, automatically select PR-78 for H₂ >20 % (GERG-2008 pending) | M | - |
| **G** | P11 | Implicit 1D PDE solver, mesh, WS, TransientPlayer + linepack gauge | XL | P7, P8 |

**Bottleneck** Wave G (P11 PDE). All other waves are independent and deliverable incrementally.

---

## Wave A - P9 and cross-cutting work (this session)

### A1. Import weather data from CSV
- Backend `import/weather.rs` - `hour,t_ext_c` (aliases `temperature`, `t`)
- API: reuse existing `WeatherStep[]` (no new endpoint)
- Frontend: `parseWeatherCsv()` + file upload in `ScenarioPanel.vue`
- Corpus `docs/testing/corpus/synthetic/demand/weather-winter-day.csv`

### A2. Weekend profiles
- Backend: `weekend_winter_weights()`, `weekend_winter_tertiary_weights()` in `demand.rs`
- Presets: category option or `day_type: weekday|weekend` flag on profile
- Frontend: weekday/weekend selector in ScenarioPanel

### A3. Save profiles by node
- Frontend: `localStorage` key `gazflow:demand-profiles:{datasetId}`
- Restore profiles when loading the network and provide a reset button

### A4. Parallel CI tests
- Use the `serial_test` crate or a module with `#[serial]` for GasLib-11, capacity and sparse solver tests
- Document `--test-threads=2` in the developer README

---

## Wave B - P10 N-1 for production

### B1. WebSocket `start_contingency_simulation`
- Messages `contingency_started`, `contingency_case`, `contingency_finished`
- Case-by-case streaming (frontend progress bar)

### B2. Map overlay
- `CesiumViewer`: red/green highlighting of nodes with limit violations (last selected case)
- `ContingencyPage` row click → highlight on the map

### B3. Export N-1 to Excel
- Sheets `summary`, `cases`, `violations`
- Use an endpoint or the existing client-side export library

---

## Wave C - P13 calibration for production

### C1. Levenberg-Marquardt (global roughness)
- `calibration/lm.rs`: 1 parameter, finite-difference Jacobian, adaptive λ
- Fall back to the current grid search if convergence fails

### C2. SCADA residual map
- `CalibrationPage`: pressure bars by node and color coding on the map for geolocated nodes

### C3. Multi-parameter (phase 2)
- Joint demand and roughness calibration is outside the scope of sprint 1

---

## Waves D–G - structured backlog

See `operational-roadmap.md` sections P12, P8, P7, P11 for task details.

### P11 PDE (wave G, next dedicated iteration)

**July 2026** Scientific improvements delivered (~70 %) include conservative finite volumes, capacitance/linepack, `flows_in`/`flows_out` and TransientPlayer. Branched networks, WS streaming, CFL and a Cesium gauge remain outstanding.

1. 1D mesh per pipe (segments = graph arcs)
2. Isothermal finite-volume equation + local linepack (C, chord conductance G)
3. Implicit integration per pipe or chain of pipes in series
4. Junction coupling (mass continuity) - branched networks in progress
5. WS + TransientChart + Cesium linepack gauge (not delivered)

---

## "Production" criteria by phase

| Phase | Done when |
|-------|------------|
| P9 | Weather file, weekend support, saved profiles, 24 h + custom series |
| P10 | N-1 WS + Excel + map of violations |
| P13 | LM convergence ≥ grid search, residuals visible per node |
| Cross-cutting work | `cargo test --lib` passes 100 % of tests with default parallelism |

---

## Current session tracking (2026-06-29)

| Task | Status |
|-------|--------|
| A1 Import weather CSV (`import/weather.rs`, `weatherCsv.ts`, ScenarioPanel) | ✅ |
| A2 Weekend profiles (`DayType`, weekend presets) | ✅ |
| A3 Profile persistence (`stores/demandProfiles.ts`, localStorage) | ✅ |
| A4 Parallel CI tests (`serial_test`, 240/240) | ✅ |
| B1 N-1 streaming over WS (`start_contingency_simulation`) | ✅ |
| B2 Map overlay for violations (CesiumViewer + ContingencyPage) | ✅ |
| B3 Export N-1 XLSX/CSV (`POST /api/contingency/export`) | ✅ |
| C1 Global Levenberg-Marquardt (`calibration/lm.rs`) | ✅ |
| C2 SCADA residual map (CalibrationPage + CesiumViewer) | ✅ |

**Verification (2026-06-15)**: `cargo test --lib` → 240/240, `npm test` → 64/64, `npm run build` passed.

### Waves D–I (2026-06-15)

| Wave | Target | Status |
|-------|-------|--------|
| D | P12 scenarios + comparison | ✅ |
| E | P8 ISA Cv + analytical Jacobian | 🟡 MVP (effective diameter for Cv, finite differences for the regulator) |
| F | P7 automatic PR-78 selection for H₂ | ✅ |
| G | P11 conservative finite-volume PDE solver + TransientPlayer + mass balance in the UI | 🟡 ~70 % |
| H | P13 multiparameter LM | ✅ MVP |
| I | Export history + OpenAPI stub | 🟡 |
