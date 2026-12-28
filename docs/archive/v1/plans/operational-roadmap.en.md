> English translation. [Archived v1 source](operational-roadmap.md) preserved verbatim.

# GazFlow implementation plan for operational use after the MVP

> Core archive 0.2.x. The behaviors and results described correspond to this version.

> For the computation engine, this plan is replaced by the [v2 core plan](../../../plans/plan-noyau-v2.md) and its [work packages](../../../plans/plan-noyau-v2-lots.md).

> Roadmap to transform GazFlow from an academic demonstrator (GasLib) into a tool usable by a gas network operator. Each phase is designed to deliver independent business value, while building the foundations for subsequent phases.

## Progress status (2026-06-29, completion plan)

| Phase | Status | Comments |
|-------|--------|-------------|
| MVP (P0–P5) | ✅ | Steady state, Cesium, WS, export, capacities |
| **P6** Import | ✅ **~100 %** | GeoJSON/CSV/Shapefile, mapping, validation, UI + map preview |
| **P7** Physics | 🟨 **~97 %** | Papay↔PR-78 blend [15–25 %] H₂, GERG for H₂>50 %, pipe thermal model pending |
| **P8** Regulation | 🟨 **~92 %** | Cv MVP, analytical Jacobian pending |
| **P9** Demand profiles | ✅ **~98 %** | Weather CSV, weekends, persistence, WebSocket time series |
| **P10** N-1 | ✅ **~100 %** | WS, export, map overlay, code complete |
| **P11** Transient | 🟨 **~95 %** | FV + devices + WS + adaptive_dt. TRR154 PDE smoke test 900 s (CI) + 24 h (`--ignored`, release) |
| **P12** Editing | 🟨 **~85 %** | Scenario diffs, ΔP/ΔQ comparison, GeoJSON export pending |
| **P13** SCADA calibration | 🟨 **~90 %** | Multi-parameter LM (≤5), demand scaling |
| Corpus tests | ✅ | `docs/testing/corpus/` + CI, **~420+** backend library tests, Vitest for the frontend |

Completion plan: `docs/plans/completion-plan.md`.

**Note (July 2026)**. The Camille NoVa workflow shipped on `main`. **P11** covers trees + cycles + devices + WS + adaptive_dt (~95 %). TRR154 = BC $\rho_*$ + spatial initial condition + PDE smoke test over 900 s / 24 h (stability measured in the [40, 68] bar band, `dt≤60`+adaptive required). This is **not** a trajectory oracle. **P7** covers the Papay↔PR-78 blend [15–25 %] + GERG for H₂>50 %.

## Context

### Existing features (MVP, phases 0–5)

- **Steady-state** solver (hybrid Newton, sparse LU / GMRES+ILU, up to ~4000 nodes).
- **GasLib XML** parser (including the path `load_network_raw` → `RawNetwork` → `GasNetwork::from_raw`).
- **Network import (P6, backend)**: GeoJSON, CSV + YAML mapping, topology validation and the trait `NetworkImporter`.
- Physical model: Darcy-Weisbach, Papay Z(P,T), dynamic density, MVP compressors (pressure ratio), open/closed valves.
- Real-time CesiumJS visualization, WebSocket and JSON/CSV/XLSX/ZIP export.
- Entry and exit capacities (verification and optimization by iterative projection).
- **Validation corpus** post-MVP: versioned synthetic fixtures + external datasets (GasLib-39, TRR154, SciGRID FR).

### What is missing for operational use

A gas transmission operator needs to simulate **their own network** beyond the GasLib cases, with **their own control devices** (pressure reducers and regulators) and **time-dependent scenarios** (transients and demand profiles). Operators also need **security of supply studies** (N-1) and **sizing studies** (topology editing), all calibrated against their **SCADA measurements**.

---

## Overview of the phases

| Phase | Name | Business objective | Prerequisites | Status |
|-------|-----|----------------|-----------|--------|
| **P6** | Import a real network | Load a network from GeoJSON/Shapefile/CSV | - | ✅ ~100 % |
| **P7** | Extended physical model | Gravity, multi-component gas, H₂, dynamic viscosity | - | 🟨 ~88 % |
| **P8** | Regulating devices | Pressure reducers, PID regulators, delivery stations | P6 | 🟨 ~92 % |
| **P9** | Demand profiles | Hourly curves, thermosensitivity, customer categories | P6 | ✅ ~98 % |
| **P10** | N-1 analysis | Automatic simulation of contingencies | P8, P9 | ✅ ~100 % |
| **P11** | Transient simulation | FV on trees and cycles with devices, WS stream, adaptive_dt, nodal initial conditions via API, TRR154 stability smoke test (no oracle) | P7, P8 | 🟨 ~95 % |
| **P12** | Topological editing | Creation/modification of the network in the UI | P6 | 🟨 ~85 % |
| **P13** | SCADA calibration | Comparison of measurements and simulations, inverse calibration | P6, P9 | 🟨 ~90 % |

```
P6 (Import) ───┬── P8 (Regulation) ────┬── P10 (N-1)
               ├── P9 (Demand) ────────┤
               ├── P12 (Editing)       │
               └── P13 (Calibration) ──┘
                                       │
P7 (Physics) ───── P8 (Regulation) ────┴── P11 (Transient)
```

### Overall effort estimate

| Phase | Complexity | Estimation |
|-------|-----------|------------|
| P6 | L | 3–4 weeks |
| P7 | M-L | 2–3 weeks |
| P8 | L | 3–4 weeks |
| P9 | M | 2 weeks |
| P10 | M | 2 weeks |
| P11 | XL | 6–10 weeks |
| P12 | L | 3–4 weeks |
| P13 | L | 3–4 weeks |

---

## Phase 6 - Importing a real network

### Problem

GazFlow reads only GasLib XML, an academic format used by no operator. Operators' network data are stored in a GIS (GeoJSON, Shapefile, PostGIS database) or business CSV/Excel files.

### Objective

Enable import of a network from standard formats (GeoJSON, CSV) and define a configurable mapping schema to adapt to each operator's naming conventions.

### Architecture

```
back/src/
├── import/
│   ├── mod.rs            ← trait NetworkImporter + dispatch ✅
│   ├── geojson.rs        ← import GeoJSON ✅
│   ├── csv.rs            ← tabular CSV import ✅
│   ├── mapping.rs        ← configurable mapping schema (YAML) ✅
│   ├── validation.rs     ← post-import topology validation ✅
│   └── shapefile.rs      ← import Shapefile (.shp/.dbf, base64 API) ✅
├── graph/
│   ├── mod.rs            ← GasNetwork + from_raw() ✅
│   └── raw.rs            ← RawNetwork / RawNode / RawPipe ✅
├── gaslib/               ← load_network_raw + GasLibImporter ✅
```

### Mapping format

```yaml
# mapping.yaml - GIS columns → GazFlow model
format: geojson
nodes:
  id_field: "ID_NOEUD"
  type_field: "TYPE"
  type_mapping:
    "ALIM": source
    "LIVR": sink
    "JONC": innode
  pressure_fixed_field: "P_CONSIGNE_BAR"
  lat_field: "geometry.coordinates[1]"
  lon_field: "geometry.coordinates[0]"
  elevation_field: "ALTITUDE_M"
pipes:
  id_field: "ID_CANA"
  from_field: "NOEUD_AMONT"
  to_field: "NOEUD_AVAL"
  length_field: "LONGUEUR_M"
  diameter_field: "DIAMETRE_MM"
  diameter_unit: mm
  roughness_field: "RUGOSITE_MM"
  roughness_unit: mm
  material_field: "MATERIAU"
```

### Tasks

| # | Task | Files | Status |
|---|-------|----------|--------|
| 6.1 | Define the trait `NetworkImporter` and the intermediate model `RawNetwork` | `import/mod.rs`, `graph/raw.rs` | ✅ |
| 6.2 | Implement GeoJSON import (nodes + arcs as FeatureCollection) | `import/geojson.rs` | ✅ |
| 6.3 | Implement configurable mapping schema (YAML) | `import/mapping.rs` | ✅ |
| 6.4 | Implement CSV import (`nodes.csv` + `pipes.csv` files) | `import/csv.rs` | ✅ |
| 6.5 | Implement Shapefile import via `shapefile` crate | `import/shapefile.rs`, `api/import.rs` | ✅ (no dedicated fixture corpus) |
| 6.6 | Topological validation post-import: connected graph, orphan nodes, loops, at least one slack | `import/validation.rs` | ✅ |
| 6.7 | Adapt `GasNetwork::from_raw()` to build the graph from `RawNetwork` | `graph/mod.rs` | ✅ |
| 6.8 | REST endpoint `POST /api/import` (file upload + mapping) | `api/import.rs` | ✅ |
| 6.9 | Frontend: import page/dialog with format selection, upload, column preview, assisted mapping | `pages/ImportPage.vue` | ✅ |
| 6.10 | Frontend: visual pre-import validation (SVG map preview, topological errors) | `components/ImportMapPreview.vue` | ✅ |
| 6.11 | Refactor GasLib parser as `NetworkImporter` implementation | `gaslib/parser.rs`, `import/mod.rs` | ✅ |
| 6.12 | Select active network (multi-network) in toolbar | `stores/network.ts`, `api/mod.rs` | ✅ |

### Tests

| ID | Test | Description | Status |
|----|------|-------------|--------|
| T6-1 | `test_geojson_import_minimal` | Import GeoJSON with 3 nodes / 2 pipes → valid `RawNetwork` | ✅ |
| T6-2 | `test_csv_import_with_mapping` | Import CSV with YAML mapping → nodes/pipes with correct fields | ✅ |
| T6-3 | `test_validation_detects_orphan_node` | Node without pipe → topological error | ✅ |
| T6-4 | `test_validation_detects_no_slack` | Network without a fixed-pressure node → error | ✅ |
| T6-5 | `test_validation_detects_disconnected_graph` | Disconnected graph → error | ✅ |
| T6-6 | `test_gaslib_as_network_importer` | GasLib parser wrapped in the trait → same result as before | ✅ |
| T6-7 | `test_import_then_solve` | Import GeoJSON → build graph → steady-state solve → convergence | ✅ |
| T6-8 | `test_api_import_upload` | `POST /api/import` with GeoJSON → network loaded and ready for simulation | ✅ |
| T6-9 | `mapping::*` | GIS field resolution (nested coordinates, ALIM/LIVR types, units m→km) | ✅ |
| T6-10 | `validation::*` + API 422 | Unknown node, empty network, disconnected graph, orphan via HTTP | ✅ |
| T6-11 | `test_api_import_*` | validate_only, CSV gravity, import inactive + selection, invalid mapping | ✅ |
| T6-12 | `test_csv_gravity_downhill_altitudes` | Downhill operating case (Δz = 150 m) | ✅ |
| T6-13 | `test_geojson_minimal_line_operateur_fields` | Slack pressure, roles, GPS and elevation from the GIS corpus | ✅ |
| T6-14 | front `importError` + store | API errors displayable, import without activation | ✅ |

Corpus entries are `docs/testing/corpus/synthetic/minimal-line/` (T6-1, T6-7, T6-13), `gravity-pipe/` (T6-2, T6-12), `topo-errors/` (T6-3–T6-5, T6-10). Verify with `./scripts/verify_test_corpus.sh`.

---

## Phase 7 - Extended physical model

### Problem

The MVP assumes pure CH₄, ignores gravity, uses a fixed Reynolds number and constant viscosity. These simplifications are acceptable for GasLib-11 (~70 bar, flat terrain) but not for a real network with elevation, biomethane, or H₂ injection.

### Objective

Enhance the physical model to cover common operating conditions: sloped terrain, multi-component gas (CH₄/C₂H₆/CO₂/N₂/H₂), dynamic viscosity, variable Reynolds number.

### Tasks

| # | Task | Files | Status |
|---|-------|----------|--------|
| 7.1 | **Gravity**: add the term $\rho g \Delta h$ to the pressure drop equation | `solver/steady_state.rs`, `solver/newton.rs` | ✅ |
| 7.2 | Propagate node elevations from parser/import into `GasNetwork` | `graph/mod.rs`, `import/mapping.rs`, `gaslib/parser.rs` | ✅ |
| 7.3 | **Multi-component gas**: structure `GasComposition { ch4, c2h6, co2, n2, h2, ... }` with Kay pseudo-critical properties | `solver/gas_properties.rs` | ✅ |
| 7.4 | Adapt Papay Z for mixtures (pseudo-Pr, pseudo-Tr) | `solver/gas_properties.rs` | ✅ |
| 7.5 | **Higher and lower heating values and Wobbe index**: calculate heating value and Wobbe index based on composition | `solver/gas_properties.rs` | ✅ |
| 7.6 | **Dynamic viscosity**: Lee-Gonzalez-Eakin (T in °R, factor 10⁻⁴) | `solver/gas_properties.rs` | ✅ |
| 7.7 | **Dynamic Reynolds number**: `pipe_resistance_hydraulic` with known flow rate; Newton retains Re=10⁷ (Jacobian stability) | `solver/steady_state.rs`, `solver/newton.rs` | ✅ |
| 7.8 | Configuration of gas composition by network (`PATCH /api/network/gas-composition`, G20 on import by default) | `api/mod.rs`, `stores/network.ts` | ✅ |
| 7.9 | Display and edit composition, higher heating value and Wobbe index in the simulation panel | `components/SimulationPanel.vue` | ✅ |
| 7.10 | Physical validation: monotonic trends (more H₂ → lower HHV, reduced gravity effect, frictional ΔP ↓ in a level pipe) | `solver/gas_properties.rs`, `steady_state.rs` | ✅ friction/gravity/H₂ Re tests |
| 7.11 | **PR-78 EOS** switches in automatically when H₂ > 20 % (replaces Papay+Kay) | `solver/eos/pr78.rs`, `gas_properties.rs` | ✅ |

### Gravity formulation

The pipe equation becomes:

$$ P_1^2 - P_2^2 = K \cdot Q |Q| + \rho_{\text{moy}} \cdot g \cdot (z_2 - z_1) \cdot (P_1 + P_2) $$

The gravitational term is linearized during Jacobian assembly (uses $P_1 + P_2$ from previous iteration).

### Multicomponent gas formulation

Pseudo-critical properties (Kay's mixing rule, Papay coupling):

$$ P_{pc} = \sum_i y_i \cdot P_{c,i}, \quad T_{pc} = \sum_i y_i \cdot T_{c,i} $$

$$ M_{\text{mix}} = \sum_i y_i \cdot M_i $$

Then $Z(P, T) = \text{Papay}(P/P_{pc}, T/T_{pc})$, $\rho(P,T) = P \cdot M_{\text{mix}} / (Z \cdot R \cdot T)$.

### Tests

| ID | Test | Description | Status |
|----|------|-------------|--------|
| T7-1 | `test_gravity_uphill_increases_pressure_drop` | Uphill pipe → greater pressure drop than in a level pipe | ✅ |
| T7-2 | `test_gravity_downhill_decreases_pressure_drop` | Downhill pipe → reduced pressure drop | ✅ |
| T7-3 | `test_gravity_flat_matches_same_elevation_offset` | Δz = 0 → identical result (global altitude offset) | ✅ |
| T7-4 | `test_gas_composition_pure_ch4_matches_legacy` | Composition 100% CH₄ → same properties as the current model | ✅ |
| T7-5 | `test_h2_blend_reduces_density` | 20% H₂ → density lower than pure CH₄ | ✅ |
| T7-6 | `test_h2_blend_reduces_pcs` | 20% H₂ → lower HHV (H₂: 12.7 MJ/m³ vs CH₄: 39.8 MJ/m³) | ✅ |
| T7-7 | `test_g20_wobbe_matches_literature_order_of_magnitude` | Wobbe index G20 ~46 MJ/Nm³ (EN 437) | ✅ |
| T7-8 | `test_dynamic_viscosity_lee_gonzalez` | CH₄ viscosity ~10⁻⁵ Pa·s at 70 bar | ✅ |
| T7-9 | `test_dynamic_reynolds_varies_with_flow` | Re increases with flow rate | ✅ |
| T7-11 | `test_pipe_resistance_hydraulic_varies_with_standard_flow` | K varies with Q via dynamic Re | ✅ |
| T7-12 | `test_newton_resistance_path_uses_turbulent_reynolds_plateau` | Newton Jacobian with Re=10⁷ (Q=0) | ✅ |
| T7-10 | `test_full_model_gaslib11_regression` | GasLib-11 with gravity (Δz=0) ≈ previous result | ✅ |

---

## Phase 8 - Pressure control devices

### Problem

A real gas network is controlled by **pressure reduction stations** (reducing pressure from one level to another) and **regulators** (maintaining a downstream pressure setpoint). The MVP models only valves (open/closed) and compressors (fixed ratio). Without regulation, the model does not reproduce operational behavior.

### Objective

Model common control devices, including pressure reducers with downstream setpoints, regulators with characteristic curves, control valves (Cv) and delivery stations.

### Physical models

**Pressure reducer or regulator with a fixed downstream pressure**
- Impose $P_{\text{aval}} = P_{\text{consigne}}$ as long as $P_{\text{amont}} > P_{\text{consigne}} + \Delta P_{\text{min}}$.
- If $P_{\text{amont}}$ drops below the setpoint, the regulator is in "bypass" (transparent) mode.
- Modeling: intermediate node with conditionally fixed pressure.

**Cv regulating valve:**

$$ Q = C_v \cdot N \cdot Y \cdot \sqrt{\frac{x \cdot P_1}{\rho_1}} $$

with $x = (P_1 - P_2) / P_1$ (pressure drop ratio), $Y$ expansion factor, $N$ dimensional constant. Linearized in the Jacobian.

**Delivery station:**
- Combination of regulator, meter, and shut-off valve.
- Minimum contractual downstream pressure $P_{\text{min,livr}}$.
- The meter has no hydraulic effect but provides the measured flow rate (useful for calibration).

### Tasks

| # | Task | Files | Status |
|---|-------|----------|--------|
| 8.1 | `ConnectionKind::PressureRegulator` + `EquipmentSpec::regulator_setpoint_bar` | `graph/mod.rs`, `graph/equipment.rs` | ✅ |
| 8.2 | `ConnectionKind::ControlValve` + `EquipmentSpec` (Cv, opening) | `graph/mod.rs`, `graph/equipment.rs` | ✅ |
| 8.3 | `ConnectionKind::DeliveryStation` + contractual P_min | `graph/mod.rs`, `graph/equipment.rs` | ✅ |
| 8.4 | Parse devices from GeoJSON/CSV (mapping) and GasLib `controlValve` | `import/mapping.rs`, `gaslib/parser.rs` | ✅ |
| 8.5 | External loop regulator: conditional downstream slack + bypass. | `solver/regulator.rs`, `solver/steady_state.rs` | ✅ |
| 8.6 | Hydraulic model of Cv valve (approximate mapping from opening → effective diameter). | `solver/steady_state.rs` | 🟡 MVP |
| 8.7 | Regulator Jacobian (finite differences on the active node row, analytical Cv term pending). | `solver/newton.rs` | 🟡 MVP |
| 8.8 | Regulator switching logic (active / bypass) with hysteresis. | `solver/regulator.rs` | ✅ |
| 8.9 | API: expose components and their states in results. | `api/mod.rs`, `SolverResult` | ✅ |
| 8.10 | Frontend map markers and device popups | `components/CesiumViewer.vue` | ✅ |
| 8.11 | Frontend device panel (editing + results) + warnings | `EquipmentControls.vue`, `SimulationPanel.vue` | ✅ |

### Tests

| ID | Test | Description |
|----|------|-------------|
| T8-1 | `test_regulator_imposes_downstream_pressure` | P_aval = setpoint when P_amont is sufficient | ✅ |
| T8-2 | `test_regulator_bypass_when_upstream_low` | P_amont < setpoint → transparent regulator | ✅ |
| T8-3 | `test_control_valve_cv_flow` | Resistance / effective diameter consistent with Cv and opening | ✅ |
| T8-4 | `test_control_valve_closed_blocks_flow` | Opening 0 % → flow rate zero | ✅ |
| T8-5 | `test_delivery_station_min_pressure` | Check that P_livraison ≥ contractual P_min | ✅ |
| T8-6 | `test_regulator_hysteresis` | No active/bypass oscillation between two iterations | ✅ |
| T8-7 | `test_mixed_network_two_regulators_converges` | Network with 2 regulators in cascade → convergence | ✅ |

---

## Phase 9 - Demand profiles

### Problem

Demands are fixed scalars. Operators work with **time profiles** based on hourly, daily and seasonal curves indexed to outdoor temperature.

### Objective

Support parametric demand profiles and time-dependent scenarios using successive steady-state solutions or inputs to a transient simulation.

### Thermal sensitivity model

Standard French distributor model (flows in Nm³/h at normal conditions):

$$ Q_{\mathrm{chauff}}(T_{\mathrm{ext}}) = \min\!\bigl(\alpha \max(0,\; T_{\mathrm{seuil}} - T_{\mathrm{ext}}),\; Q_{\mathrm{chauff,max}}\bigr) $$

$$ Q_{\mathrm{ref}}(T_{\mathrm{ext}}) = Q_0 + Q_{\mathrm{chauff}}(T_{\mathrm{ext}}), \qquad Q_h = Q_{\mathrm{ref}}(T_{\mathrm{ext}})\, m_h $$

- $Q_0$: base consumption (domestic hot water, cooking, continuous processes) - independent of temperature.
- $\alpha$: thermal sensitivity gradient (Nm³/h/°C) - depends on customer category.
- $T_{\mathrm{seuil}}$: non-heating temperature (~16–18 °C according to climatic zone; preset 17 °C for zones H1–H2).
- $Q_{\mathrm{chauff,max}}$: optional upper limit (extreme cold saturation) for residential / commercial presets.
- $m_h$: daily multiplier ($\bar m = 1$) - distinct residential and commercial profiles and a flat industrial profile.

Presets target **delivery points or aggregated withdrawal posts**, not individual dwellings.

### Tasks

| # | Task | Files | Status |
|---|-------|----------|--------|
| 9.1 | Struct `DemandProfile`: base + gradient + threshold + customer category + normalized daily curve | `solver/demand.rs` | ✅ |
| 9.2 | Predefined categories: residential, commercial, industrial (typical daily profiles) | `solver/demand.rs` | ✅ |
| 9.3 | Function `resolve_demands(profiles, T_ext, datetime) → HashMap<String, f64>` | `solver/demand.rs` | ✅ |
| 9.4 | Import of profiles from CSV (node, category, Q0, alpha, T_seuil) | `import/demand_profiles.rs` | ✅ |
| 9.5 | **Multi-time-step simulation**: loop over a time series (T_ext hourly), steady-state resolution at each step, aggregation of results | `solver/timeseries.rs` | ✅ |
| 9.6 | API: endpoint `POST /api/simulate/timeseries` with weather series + profiles | `api/mod.rs` | ✅ |
| 9.7 | API: WebSocket `start_timeseries_simulation` with step-by-step streaming | `api/ws.rs` | ✅ |
| 9.8 | Frontend time-dependent scenario (T_ext, node profiles, weather CSV, weekend) | `components/ScenarioPanel.vue` | ✅ |
| 9.9 | Frontend time-series charts (minimum pressure, total withdrawal) | `components/TimeseriesChart.vue` | ✅ MVP |
| 9.10 | Frontend map animation (time slider, changing colors) | `components/CesiumViewer.vue` | ✅ MVP |

### Tests

| ID | Test | Description |
|----|------|-------------|
| T9-1 | `test_demand_profile_zero_below_threshold` | T_ext > T_seuil → Q = Q_0 (no heating) | ✅ |
| T9-2 | `test_demand_profile_linear_above_threshold` | T_ext = T_seuil - 10 → Q = Q_0 + 10α | ✅ |
| T9-3 | `test_daily_profile_normalization` | Daily shares $s_h$ sum to 1 and multipliers $m_h$ average 1 | ✅ |
| T9-4 | `test_resolve_demands_residential_winter` | Residential, T_ext = -5°C, 7h → high demand | ✅ |
| T9-5 | `test_timeseries_24h_converges_all_steps` | 24 hourly steps → all converge | ✅ |
| T9-6 | `test_timeseries_warm_start_speeds_up` | Warm-start of step N from step N-1 → with fewer iterations | ✅ |

---

## Phase 10 - N-1 security of supply analysis

### Problem

The operator must verify that the network remains operational in the event of the failure of a critical element (regulatory requirement for supply security). Currently, a manual contingency simulation would need to be launched for each scenario, which is impractical for a network of 500+ elements.

### Objective

Automate the launch of a battery of contingency simulations (N-1), aggregate the results, and generate an actionable report.

### N-1 definition

For each critical element $e$ within a set of critical elements $\mathcal{C}$:
1. Remove $e$ from the network (close the valve, disconnect the supply, take the pipe out of service).
2. Solve the steady-state on the degraded network.
3. Check constraints: $P_i \geq P_{\min}$ at delivery points, source flows within capacity.

**Result**: contingency matrix - for each removed element, which nodes are in violation and by how much.

### Tasks

| # | Task | Files | Status |
|---|-------|----------|--------|
| 10.1 | Struct `ContingencyCase { element_id, element_type, action }` | `solver/contingency.rs` | ✅ |
| 10.2 | `generate_n_minus_1_cases` : sources, valves, compressors | `solver/contingency.rs` | ✅ |
| 10.3 | `apply_contingency`: degraded network | `solver/contingency.rs` | ✅ |
| 10.4 | Parallel execution via Rayon | `solver/contingency.rs` | ✅ |
| 10.5 | `ContingencyReport` + pressure violations | `solver/contingency.rs` | ✅ |
| 10.6 | Red/green cases | `solver/contingency.rs` | ✅ |
| 10.7 | API `POST /api/contingency` (scope all / sources / custom) | `api/mod.rs` | ✅ |
| 10.8 | WebSocket `start_contingency_simulation` | `api/ws.rs` | ✅ |
| 10.9 | Frontend `ContingencyPage.vue` | `pages/ContingencyPage.vue` | ✅ |
| 10.10 | Map overlay for violations | `CesiumViewer.vue`, `ContingencyPage.vue` | ✅ |
| 10.11 | Export N-1 XLSX/CSV | `api/export.rs`, `POST /api/contingency/export` | ✅ |

### Tests

| ID | Test | Description |
|----|------|-------------|
| T10-1 | `test_generate_cases_covers_all_sources` | All sources appear in the generated cases |
| T10-2 | `test_apply_contingency_removes_pipe` | Pipe removed → network has one fewer edge, still connected (or diagnostic) |
| T10-3 | `test_apply_contingency_disconnects_detects` | Removal of a pipe disconnecting the network → explicit diagnostic |
| T10-4 | `test_n_minus_1_parallel_deterministic` | Identical results in 1 thread and N threads |
| T10-5 | `test_n_minus_1_report_identifies_red_cases` | At least one red case when the network is fragile |
| T10-6 | `test_n_minus_1_gaslib11_all_green` | GasLib-11 (oversized) → all green cases |

---

## Phase 11 - Transient simulation

### Problem

A steady-state solution provides a snapshot. Operators need to model pressure wave propagation, changes in linepack and the response over time to demand variations and events (valve closure, compressor startup).

### Objective

Implement a transient isothermal 1D solver based on Saint-Venant equations for compressible gases, with an implicit stable scheme.

### Equations

1D hyperbolic system (conservative form, isothermal):

$$ \frac{\partial \rho}{\partial t} + \frac{\partial (\rho v)}{\partial x} = 0 \quad \text{(continuity)} $$

$$ \frac{\partial (\rho v)}{\partial t} + \frac{\partial (\rho v^2 + P)}{\partial x} = -\frac{f}{2D} \rho v |v| - \rho g \sin\theta \quad \text{(momentum)} $$

With $P = \rho Z R T / M$ (equation of state).

### Numerical scheme adopted

**Conservative finite volume** (isothermal, 1D) on mesh per pipe:

- Each pipe is discretized into $N_x$ cells (`n_cells_per_pipe`).
- **Capacitance** $C = A L\,(\partial\rho/\partial P)/\rho_n$ per cell (Nm³/bar): consistent storage with $Q$ in Nm³/s.
- **Conductance** $G$ **chorded** (lagged) between adjacent cells.
- Implicit integration; network-wide Picard iteration (trees + cycles), `picard_relax` (default 0.35).
- API modes: `quasi_steady` and `pde` (FV trees/cycles + algebraic components).
- Fixed time step or `adaptive_dt` (α·C/G + wave hint): delivered; long-duration TRR154 acceptance tests: `dt_s≈60` + adaptive.

### Tasks

| # | Task | Files | Status |
|---|-------|----------|--------|
| 11.1 | Mesh 1D per pipe (`n_cells_per_pipe`) | `solver/transient/mesh.rs` | ✅ |
| 11.2 | Transient FV conservative system (C, G chorded) | `solver/transient/system.rs` | ✅ |
| 11.3 | Source/sink boundary conditions + `flows_in`/`flows_out` | `solver/transient/boundary.rs` | ✅ |
| 11.4 | Temporal integration (implicit, `adaptive_dt`, Picard) | `solver/transient/time_integration.rs` | ✅ |
| 11.5 | Steady-state initialization / nodal initial conditions / QS·PDE modes | `solver/transient/mod.rs` | ✅ |
| 11.6 | Temporal events (valve, demand, setpoint) | `solver/transient/events.rs` | ✅ |
| 11.7 | Aggregated linepack $M = \sum \rho A L$ | `solver/transient/linepack.rs` | ✅ |
| 11.8 | Transient REST API (including initial conditions, `picard_relax`, `adaptive_dt`) | `api/mod.rs` | ✅ |
| 11.9 | Transient WebSocket streaming | `api/ws.rs` | ✅ |
| 11.10 | Frontend timeline + player | `components/TransientPlayer.vue` | ✅ MVP |
| 11.11 | Dedicated P(t), Q(t) plots | `components/TransientChart.vue` | ⬜ |
| 11.12 | Linepack inventory by zone | `components/LinepackGauge.vue` | ⬜ (linepack in API steps) |
| 11.13 | Corpus TRR154 GasLib-11 (ρ_*, spatial initial conditions, smoke 900 s / 24 h) | `solver/transient/trr154.rs` | ✅ smoke (no oracle) |

### Tests

> **Note:** the IDs **feature P11** (T11-1…T11-8) below are roadmap phase tests. They are **distinct** from the IDs **pack validation T11–T16** (`scripts/validation-pack.sh`, thresholds in `docs/science/validation.md`).

| ID | Test | Description |
|----|------|-------------|
| T11-1 | `test_transient_steady_initial_stays_steady` | Initial conditions = steady state, no event → solution remains constant |
| T11-2 | `test_transient_step_demand_propagates` | Sudden increase in demand → pressure depression wave propagates |
| T11-3 | `test_transient_mass_conservation` | Total mass in the network = integral(entrances) - integral(exits) within ε |
| T11-4 | `test_transient_valve_closure_pressure_wave` | Valve closure → water hammer (upstream pressure peak) |
| T11-5 | `test_linepack_decreases_on_excess_demand` | Demand > supply → linepack decreases |
| T11-6 | `test_transient_converges_to_steady_state` | After a transient, if constant conditions → converge to the new steady state |
| T11-7 | `test_transient_2_node_analytical` | Single pipe with known analytical solution → error < 1% |
| T11-8 | `test_cfl_adaptive_timestep` | Time step adapts: smaller when gradients are steep |

---

## Phase 12 - Topological editing

### Problem

The interface is read-only for the topology. For sizing studies (network extension, reinforcement, branching), the engineer must be able to modify the network graphically.

### Objective

Enable creation, modification, and deletion of network elements directly within the UI, with saving and versioning of topological scenarios.

### Tasks

| # | Task | Files | Status |
|---|-------|----------|--------|
| 12.1 | API CRUD nodes / pipes | `api/network_edit.rs` | ✅ |
| 12.2 | Incremental validation after modification | `import/validation.rs` | ✅ |
| 12.3 | Topological scenarios (differences vs baseline) | `graph/scenarios.rs`, `api/scenarios.rs` | ✅ |
| 12.4 | Advanced map editing (snap, draw pipe) | `CesiumViewer.vue` | 🟡 MVP |
| 12.5 | Editor tools palette | `components/EditorToolbar.vue` | ✅ |
| 12.6 | Properties panel | `components/PropertyPanel.vue` | ✅ |
| 12.7 | Undo/redo | `stores/editor.ts` | ✅ |
| 12.8 | Export modified network (GeoJSON, CSV) | `api/export.rs` | ⬜ |
| 12.9 | Compare ΔP/ΔQ across scenarios | `ComparePanel.vue`, `POST /api/simulate/compare` | ✅ |

### Tests

| ID | Test | Description |
|----|------|-------------|
| T12-1 | `test_add_node_and_pipe_api` | Addition of a node + pipe → extended network ready for simulation |
| T12-2 | `test_delete_pipe_api` | Delete a pipe → network remains connected (or error) |
| T12-3 | `test_modify_diameter_changes_result` | Change diameter → different simulated pressure |
| T12-4 | `test_scenario_diff_roundtrip` | Create variant → save → reload → identical network |
| T12-5 | `test_undo_redo_consistency` | Addition + undo → network identical to the original |

---

## Phase 13 - Calibration against SCADA measurements

### Problem

A "raw" network model derived from GIS yields results far from reality (unknown roughnesses, estimated demands, simplified geometry). Calibration consists of adjusting the model parameters to reproduce field measurements.

### Objective

Provide a calibration workflow: import of SCADA measurements (pressures, flow rates at stations), comparison between simulation and measurements, and inverse optimization of parameters (roughnesses, unmeasured demands).

### Formulation

Inverse problem (non-linear least squares):

$$ \min_{\boldsymbol{\theta}} \sum_{k \in \mathcal{M}} w_k \left( y_k^{\text{sim}}(\boldsymbol{\theta}) - y_k^{\text{mes}} \right)^2 $$

where $\boldsymbol{\theta}$ is the vector of parameters to calibrate (roughnesses $\varepsilon_j$, unmeasured demands $d_i$), $y_k$ are the measurements (pressures, flow rates), $w_k$ are the weights (inverse of measurement uncertainty).

The **Levenberg-Marquardt** algorithm reuses the existing forward solver as a black box.

### Tasks

| # | Task | Files | Status |
|---|-------|----------|--------|
| 13.1 | Struct `ScadaMeasurement` | `calibration/mod.rs` | ✅ |
| 13.2 | Import SCADA CSV | `calibration/import.rs` | ✅ |
| 13.3 | `CalibrationParameter` (global roughness, per pipe, `DemandScale`) | `calibration/mod.rs` | ✅ |
| 13.4 | Weighted objective function | `calibration/objective.rs` | ✅ |
| 13.5 | Levenberg-Marquardt (global + multi-param ≤5, FD) | `calibration/lm.rs`, `optimizer.rs` | ✅ MVP |
| 13.6 | RMSE, R², residuals ratio | `calibration/report.rs` | ✅ |
| 13.7 | API `POST /api/calibrate` | `api/mod.rs` | ✅ |
| 13.8 | Calibration page | `pages/CalibrationPage.vue` | ✅ |
| 13.9 | Scatter plot of simulated versus measured values | `components/CalibrationChart.vue` | ⬜ |
| 13.10 | Pressure residuals map | `CalibrationPage.vue`, `CesiumViewer.vue` | ✅ |

### Tests

| ID | Test | Description |
|----|------|-------------|
| T13-1 | `test_calibration_perfect_data_recovers_params` | Synthetic perfect data → calibration recovers exact parameters |
| T13-2 | `test_calibration_noisy_data_improves_fit` | Noisy data → post-calibration RMSE < pre-calibration RMSE |
| T13-3 | `test_calibration_respects_bounds` | Calibrated parameters remain within physical bounds |
| T13-4 | `test_calibration_report_metrics` | Report includes RMSE, R², Nash-Sutcliffe, number of iterations |

---

## Recommended implementation order

### Wave 1 - Foundations (P6 + P7 in parallel)

Real network input (P6) and extended physical model (P7) are independent and constitute the two essential pillars for the rest. Develop them in parallel with two teams/agents.

**Deliverable V1**: users can load a GeoJSON network with topography and multi-component gas, and simulate it in steady state.

**V1 progress (2026-06-12)** :
- ✅ Import GeoJSON/CSV/Shapefile + YAML mapping + topology validation (backend)
- ✅ API `POST /api/import`, UI import, multi-network selection
- ✅ GasLib refactored via `RawNetwork`
- ✅ P7: gravity, multi-component, Lee-Gonzalez viscosity, dynamic Reynolds number, composition G20 by network
- ✅ Pre-import map (6.10)

### Wave 2 - Daily operations (P8 + P9)

The regulation components (P8) and demand profiles (P9) make the tool usable on a daily basis by an operator. P8 relies on the extended model (P7) for gravity. P9 depends on the import (P6) for node-level profiles.

**Deliverable V2**: steady-state simulation of a real network with regulators, on hourly weather scenarios.

### Wave 3 - Analysis and planning (P10 + P12)

The N-1 analysis (P10) and topological editing (P12) enable planning and safety studies. These can be developed in parallel.

**Deliverable V3**: the engineer can test network variants and verify N-1 resilience.

### Wave 4 - Maturity (P11 + P13)

The transient (P11) and SCADA calibration (P13) are the most complex and benefit from the stability of previous phases. The transient is the largest part of the plan.

**Deliverable V4**: transient simulation calibrated on real data - the tool is operationally mature.

---

## Risks and mitigations

| Risk | Impact | Phase | Mitigation |
|--------|--------|-------|------------|
| GIS formats are too varied among operators | P6 blocked by the diversity of data | P6 | Configurable mapping (YAML) and strict post-import validation |
| Regulators create strong non-linearities (active switching/bypass) | Newton iteration diverges | P8 | Hysteresis + under-relaxation + continuation |
| Unstable transient solver (CFL, shocks) | P11 unusable | P11 | Implicit scheme (unconditionally stable), adaptive time step, TVD limiter for an explicit scheme |
| Ill-conditioned inverse problem (calibration) | Calibration does not converge | P13 | Tikhonov regularization, physical bounds, redundant data |
| High H₂ composition (>20%) invalidates Papay | Physically false results | P7 | PR-78 auto beyond 20 % H₂ (✅); GERG-2008 auto beyond 50 % H₂ (✅, fallback PR-78) |
| Excessively fine transient mesh → prohibitive computation time | P11 unusable in interactive mode | P11 | Adaptive mesh + parallelism with Rayon + fast solve option (coarse mesh) |
| Absence of SCADA data for calibration (operator confidentiality) | P13 cannot be tested | P13 | Synthetic data for testing, architecture "bring your own data" |

---

## References

- Osiadacz, A.J. (1987). *Simulation and Analysis of Gas Networks*. Gulf Publishing.
- Chaczykowski, M. (2010). Transient flow in natural gas pipeline - The effect of pipeline thermal model. *Applied Mathematical Modelling*, 34(4), 1051-1067.
- Ke, S.L., Ti, H.C. (2000). Transient analysis of isothermal gas flow in pipeline network. *Chemical Engineering Journal*, 76(2), 169-177.
- ISO 12213 (2006). Natural gas - Calculation of compression factor.
- GERG-2008: Kunz, O., Wagner, W. (2012). The GERG-2008 wide-range equation of state for natural gases and other mixtures. *J. Chem. Eng. Data*, 57(11), 3032-3091.
- Ríos-Mercado, R.Z., Borraz-Sánchez, C. (2015). Optimization problems in natural gas transportation systems. *Applied Energy*, 147, 536-555.
- Koch, T. et al. (2015). *Evaluating Gas Network Capacities*. SIAM MOS.
- Decree of 13 July 2000 establishing safety regulations for gas distribution via pipelines (France).
