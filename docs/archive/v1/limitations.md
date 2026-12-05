# Model limitations — GazFlow

> Archive du noyau 0.2.x. Les comportements et résultats décrits correspondent à cette version.

This document describes the known limits of the solver in its current state. It complements `docs/science/equations.md` (model) and `docs/science/validation.md` (tests).

## Défauts connus (audit décembre 2026)

Les résultats du moteur 0.2.x sont indicatifs. L'[audit scientifique](../../science/audit-2026-12.md) décrit les défauts du modèle à l'origine du [plan noyau v2](../../plans/plan-noyau-v2.md) :

- **A-C1**. Le régulateur transforme son aval en nœud à pression imposée qui peut fournir ou absorber du gaz en rompant le bilan de masse.
- **A-C2**. Le calcul stationnaire impose un débit plancher de signe arbitraire aux éléments quasi transparents, y compris à différence de pression nulle.
- **A-C4**. Le modèle transitoire parabolique omet l'inertie, ce qui empêche la propagation acoustique.
- **A-M2**. Le parseur interprète le coefficient de perte singulière `dragFactor` des résistances GasLib comme une rugosité de conduite en millimètres.
- **A-M7**. Le parseur ignore les propriétés du gaz déclarées par GasLib. L'API impose du méthane pur pour ces jeux de données.
- **A-M13**. Le modèle de station autorise le débit inverse et la jacobienne omet la dérivée du coefficient en régime plafonné.
- **A-M14**. La conversion de la hauteur adiabatique en taux utilise le rendement dans le calcul du taux. La conversion du débit à l'aspiration omet le rapport de compressibilité $Z_{\mathrm{in}}/Z_n$.

## Domaine des stations v2

Les essais L5 portent sur le régime établi. Le démarrage mécanique et la réponse temporelle du contrôleur anti-pompage restent hors du modèle de station. Le recyclage représente un équilibre avec circuit déclaré. Une unité à piston dont les données ne caractérisent pas le couple admissible ou le volume réduit porte un diagnostic explicite. Les valeurs d’une étude stationnaire dépendent des consignes, des pressions de référence, du combustible et du modèle de gaz consignés avec le résultat. [Loi de station](../../science/model/station-local-law.md) · [Études de service](../../science/validation/stations/service.md)

## 1. Physical limits

- **Steady state** is the default operational mode; **transient** supports two modes:
  - `quasi_steady`: re-solves steady-state at each step (MVP, no wave propagation between steps).
  - `pde` uses a parabolic, 1D isothermal diffusion model advanced by implicit Euler on meshable pipes (Pipe/ShortPipe/Valve/Resistor). Trees use a leaf-to-root flow sweep, and cycles use a spanning tree and chord Dirichlet conditions. Regulators and compressors are algebraic links (P_set / r·P_in). Disconnected networks and missing pressure anchors trigger a quasi-steady fallback.
- Isothermal assumption (uniform gas temperature 288.15 K in pipes; outdoor $T_{\mathrm{ext}}$ affects demand only).
- **EOS**: homogeneous GERG-2008 states evaluated by the core across the hydrogen range. [Model and domain](../../science/model/01-gas.md)
- When dynamic Reynolds is evaluated, the core applies Lee-Gonzalez-Eakin without H₂ and a one-fluid Lennard-Jones correlation with H₂. The gas composition form and `PATCH /api/network/gas-composition` accept five constituents, with G20 (pure methane) and G25 as reference presets.
- Gravity included (`ρ g Δz` in the P² equation); altitude from import/GasLib.
- **Pipe friction (corrected in 0.2.0)**: standard-flow P² law with $K = f L \rho_n p_n Z T/(Z_n T_n D A^2)$ (`equations.md` §1.2b). Before 0.2.0 the losses were 2 000 to 4 000 times too small; results produced with 0.1.0 on real networks are not physically meaningful.
- Friction factor on the turbulent plateau $Re = 10^7$ in the steady solver, IPOPT and the PDE transient (same law everywhere). `pipe_resistance_hydraulic` with dynamic Reynolds exists but is not used on the solve path. At $Re \approx 10^6$ this underestimates $f$ by up to ~20 % on smooth pipes; transport pipes at $Re \ge 5\cdot10^6$ are within a few percent.
- Newton Jacobian freezes $K$ (no $dK/d\pi$ through $Z(P)$): quasi-Newton, a few percent on the derivative, no effect on the converged point.
- Compressors: simplified pressure-lift MVP (ratio P² coefficient, not full enthalpic balance). Optional **`.cs` performance maps** (measurement / biquadratic modes): outer loop updates `compressor_ratio_max` from head/speed search; **in-Newton recoupling** (`GAZFLOW_NEWTON_COMPRESSOR_MAP`, default on in map modes) evaluates map ratio each Newton iteration (semi-implicit Jacobian). Operating ratio from catalogue (~1,08/stage); pressure cap from `.net` (e.g. 4,09 transport) stored separately (`compressor_pressure_cap_ratio`); **dynamic outlet cap** `pressureOutMax / P_in` (Phase VI) bounds the map target so hard coupling `P_out = r·P_in` respects the physical outlet limit. Legacy blend fallback remains for networks without `.cs`.
- Flow variable: normal volumetric flow (Nm³/s) at **15 °C / 1,01325 bar**; PCS/PCI/Wobbe use the **ISO 6976 0 °C / 0 °C** basis. The volumetric result requires a metering compression factor above 0.9. [Reference conditions](equations.md#24-reference-states-hydraulics-vs-calorific-values)
- **P8 regulators**: outer loop + downstream slack; bypass with hysteresis; isothermal expansion (no Joule–Thomson). Hydrostatic threshold uses $\rho(P_{\text{consigne}}, T_{\text{défaut}})$ from gas composition (not a fixed $\rho = 50\ \text{kg/m}^3$). Control valves: **effective diameter** from $C_v$ and opening (not full ISA gas choking). Regulator Jacobian: finite-difference row coupling (not fully analytic).
- **P9 demand**: quasi-steady hourly timeseries (no linepack coupling between hourly steps); scalar $T_{\mathrm{ext}}$ per step; weather CSV with unique hours; weekday/weekend profiles; $\bar m_h = 1$ when all $w_h \ge 0$.
- **P13 calibration**: residuals $r_i = y_i - \hat y_i$; LM on global roughness and up to **5 parameters** (roughness + `DemandScale`); per-pipe strategy uses grid search for many pipes.
- **P11 linepack**: $M = \sum \rho(P_{\mathrm{moy}})\, A\, L$ on active pipes (aggregated, not spatially resolved except PDE MVP on trees+cycles with algebraic equipment).

## 2. Numerical limits

- Convergence depends on initialisation, line search, and optional Jacobi fallback.
- Very large networks may require continuation strategies and warm-start.
- **Partial continuation**: when charge ramping stops before 100 % demand, the solver may return a converged state at a lower scale (`demand_scale_achieved` < 1); results are valid only for that fraction of nominal demand.
- **Continuation tiers**: intermediate demand scales use a relaxed residual tolerance (max(0.05, 100× final tolerance)); only the final scale at 100 % demand uses the preset tolerance. Compressor pressure uplift is ramped with the current continuation scale (`network_with_scaled_compressor_lift`).
- **Floating connected components**: if the hydraulically active subgraph splits into several components without a fixed-pressure node, the Newton solver anchors **one numerical pressure reference per component** (largest |demand| node at the current iterate, else lowest index, else 70 bar). This is a **Jacobian regularisation**, not a GasLib boundary condition; `pressureMin`/`pressureMax` from `.net` are operational bounds, not used as anchors. Distribution networks with a single connected active graph are unaffected.
- PDE transient: optional `adaptive_dt` (`α·C/G` + wave hint; floor `max(1s, 5% dt_max)`; scheme remains implicit). Trees: leaf→root FixedFlow with `sink = demande − ΣQin_enfants − Q_organes`. Cycles: spanning-tree + chord Dirichlet. Regulators/compressors: P constraint + **flow transmission** (demand fold + `equipment_outflow_from`).
- **PDE event snap**: transient events are applied at the **end** of the time step whose `dt` is snapped so the step boundary lands on `t_event` (BC stable during the step; topology rebuild after integration). Events at the current time are applied before integration without advancing `time_s`. Reported `linepack_kg` is post-rebuild (consistent with step pressures/flows). A PDE step that lands on a disconnecting event is still recorded before the QS fallback.
- **PDE rebuild**: after each successful event, `fixed_pressure_nodes` is rebuilt from network anchors only, then equipment outlets are synced (no accumulation of stale fixed nodes). `build_pipe_contexts` reuses prior pipe state when geometry (`length_km`, `diameter_mm`, `roughness_mm`, `n_cells`) is unchanged, preserving linepack on surviving pipes.
- **PDE `flows` / `flows_in` / `flows_out`**: keys = meshable pipes still hydraulically active only (a closed pipe disappears from the maps; clients must not assume `Q=0` ghost entries). Picard non-convergence inflates step `residual` (≥ 1) and sets `converged: false`; reported `residual` on trees is the nodal mass imbalance [Nm³/s], not pressure delta. `total_iterations` sums Picard effort. One automatic `dt/2` Picard retry is attempted on non-convergence before keeping the original step with `converged: false`.
- If an event (e.g. disconnecting `ValveClose`) makes the network PDE-ineligible mid-run, the remainder of the horizon falls back to quasi-steady (`limitation` mentions `PDE→quasi-steady fallback`). The first QS solve is warm-started from the last PDE nodal pressures.
- **Transient WebSocket**: `start_transient_simulation` streams `transient_step` / `transient_finished` (same pattern as timeseries).
- **PDE boundary mass balance (transient)**. The scheme advances storage with $C(P_{\mathrm{old}})\Delta P$, computes linepack separately from cell densities and recomputes reported boundary flows. `test_pde_mass_balance_integrated` checks the resulting cumulative mass-balance error against a **5 %** relative tolerance on its demand-step case (A-M20). Steady-state smoke tests check $|Q_{in} − Q_{out}| < 10^{-4}$ Nm³/s and $|ΔM| < 10^{-3}$ kg per step.
- **PDE segment conductance**: $G = 2 P_{\mathrm{ref}} / (R \sqrt{Q_{\mathrm{prev}}^2 + \varepsilon^2})$ with $\varepsilon = 10^{-3}$ Nm³/s. Chord consistent with $P_1^2 - P_2^2 = R Q|Q|$ and $\Delta\pi \approx 2 P_{\mathrm{ref}} \Delta P$ ($\Delta P = R Q^2 / (2 P_{\mathrm{ref}})$), regularized at zero flow. Coupling $Q \approx G\,\Delta P$ (bar) in the implicit Euler step. **$G$ is lagged** at $Q_{\mathrm{prev}}$ (previous-step interface flow), not the implicit $Q$ of the current step: quasi-Newton chord linearization. The factor **2** in $2 P_{\mathrm{ref}}$ is intentional to recover steady $\Delta P = R Q^2 / (2 P_{\mathrm{ref}})$.
- **PDE storage capacitance** (corrected): $C = A L\, (\partial\rho/\partial P) / \rho_n$ in Nm³/bar, consistent with $Q$ in Nm³/s and linepack $M = \rho A L$ aggregated in Nm³ via $\rho_n$.

## 2.1 Transport GasLib (`.cdf`, `.scn`)

- **Default topology**: valves and control valves are **open** after parsing; combined decisions (`.cdf`) and scenario boundaries close or activate equipment explicitly.
- **`.cdf` routing**: when a `.cdf` file exists next to the loaded `.net` (including versioned symlinks such as `GasLib-582.net` → `GasLib-582-v2-….net`), the solver selects combined routing decisions before the steady-state solve (screening + optional full validation of top candidates). A routing is applied **only if it improves the default open topology** (connectivity first, then screening score); otherwise the baseline is kept. Connectivity of the active subgraph to all demand and fixed-pressure nodes is required.
- **Transport scenarios**: un nœud slack pression est détecté (ex. `sink_109` sur GasLib-582) ; son débit nominé est retiré avant solve car P fixe + Q imposé serait sur-contraint. Les autres entries/exits gardent Q nominé (égalité) ; les enveloppes pression du `.scn` ne sont pas imposées au Newton (bornes `.net` en post-contrôle seulement).
- **Scenario pressure anchors (transport, GasLib-582+)**: fermeture numérique DOF via `enrich_scenario_with_balance_hub` et refinement itératif bench. Gain réel nomination intacte : 5 → **2,045 m³/s** (v13–v17). v18 abandon Q sur boundaries abaisse le résidu effectif (~2,0) mais **viole la nomination** — comparer `nomination_mass_balance`, `boundary_nomination_slips` et `mass_balance` dans le JSON `compressor_diag`. Sur-ancrage dégrade le résidu.
- Disable automatic routing with `GAZFLOW_SKIP_CDF_ROUTING=1` (or `GAZFLOW_SKIP_CDF=1`).
- **Compressor map modes** (`GAZFLOW_COMPRESSOR_MAP_MODE`): `legacy`, `measurement`, `biquadratic`. In-Newton map (v17), head Jacobian (v19), enthalpic cap (v20), energy closure H_map↔H_req (v21) — all opt-in except v17 in map modes. See [GasLib-582 bench](diagnostics/gaslib-582-compressor-bench.md).
- **Compressor outer loop (fallback)**: after continuation failure on transport networks (≥200 nodes with high-ratio compressors), a progressive blend schedule ramps `compressor_ratio_max` toward nominal (`GAZFLOW_SKIP_COMPRESSOR_OUTER=1` to disable; `GAZFLOW_COMPRESSOR_OUTER=1` to force on smaller networks). With map modes, outer loop applies `find_operating_point_for_mode` and guarded ratio steps until residual settles or partial accept.
- **CDF screening**: multi-scale evaluation via `GAZFLOW_CDF_SCREEN_SCALES` (default `0.15,0.4` for N>500); routings that fragment the active graph (multiple components without fixed pressure) are rejected on large networks. On large connected baselines (no floating components, N>500), CDF screening is **skipped by default**; set `GAZFLOW_FORCE_CDF_ROUTING=1` to run it anyway.

## 2.2 NoVa product path (UI / API)

- **V2 typed study** uses 60 bar absolute at `entry01` as a search initialization for the GasLib-11 fixtures. The search pressure may move within the declared limits. A finite search without a verified replay receives `not_found`. A physical balance or isolation certificate is required for `infeasible`.
- **V2 transient** starts from a stationary solution or a declared pipe history. The reader shows the accepted model states and final diagnostic. Pipe inventory stays within the modeled domain; schedule isolation by an explicit cut-off element. The thermal and composition options require a traceable stationary start. A supplied hydraulic profile alone cannot define their initial inventory.

- **Solve with `scenario_id`** uses `resolve_simulation_demands`: nominal Q from the `.scn` plus partial client overrides merged before the WS solve. An explicit **`0` shut-off is kept** (`HashMap::insert`); it is not treated as “use scenario Q”.
- **UI validation chain** (Tenue pression `/map` and Workspace): shared `demandOverrides` / `startValidation` / `applySinkReduction`. Re-validating the **same** nomination keeps the capacity table so Camille can save the reduced `.scn` after Reduce. Changing nomination or a full reset clears the table.
- **Study-first chrome** (sept. 2026): `StudyContextBar` (network → nomination → holding), not a KPI / global status bar. After a current verdict, `StudyNextSteps` (other nomination, N-1, study dossier) at equal weight. The NoVa stepper component is not mounted.
- **Demo nominations**: in-session GasLib-11 XML (`demoNominations.ts`), not the GasLib archive. Jour and pointe share the same entry/exit flows; pointe tightens `exit01` to 68–72 barg. The demo selects pointe and runs validation. **Since 0.2.0** both fail on pressure (no entry pressure is fixed, the `entry03` hub sits at 40 bar) until the UI path sends a `pressure_reference`; HTTP validate with `entry02` at 60 bar gives jour Feasible, pointe PressureReachability on `exit01`.
- **Capacity study** (`POST /api/nova/capacity`) reads the **registered `.scn`**, not in-session slider overrides. To study a reduced case, save the reduced nomination first. A sink with nominal Q ≈ 0 is vacuously feasible (`feasible_fraction = 1`, not a reduction target).
- **N-1 gate**: `scenarioStale` (active nomination ≠ last validated `scenario_id`), including before the first run. Dirty **banners** use `scenarioDirty` (false until a run exists).
- **Explicit pressure reference** (`POST /api/nova/validate`, `pressure_reference: {node_id, pressure_bar}`): the named entry or exit becomes the **only** fixed-pressure node (absolute bar, within its `.net` bounds); automatic anchors (balance hubs, junction anchors) are removed and its flow is computed. Without it, GasLib nominations that fix no entry pressure let GazFlow anchor a zero-flow boundary (GasLib-11: `entry03` at its 40 bar lower bound), which absorbs any supply/demand gap and pins the pressure level. The response always reports `balancing_nodes` (every fixed-pressure node and its computed injection), `mass_balance`, `iterations`, `residual_m3s` and a `model` stamp (version, SHA-256 of the network file, the solved network and the nomination, units, gas, friction law, solver settings); `report_boundaries: true` adds pressures and margins at entries/exits and compressor states.
- **Pressure diagnostics** are post-hoc envelope checks on the converged result (except capacity study and N-1, which use `network_with_scenario_boundaries_for_nova`).
- **IPOPT (chercheur NoVa in-repo)** : avec le feature `nlp-ipopt` (image Docker back), l'escalade est **on-notsolved** par défaut. Newton d'abord ; si `NotSolvedLocal`, IPOPT cherche un point sur le **même modèle** que le solveur (`evaluate_state`). Désactiver : `GAZFLOW_NOVA_IPOPT_ESCALATION=off`. Le verdict compact (HTTP / Workproba) n'embarque pas les cartes P/Q ; l'UI les lit via `GET /api/nova/runs/{id}/state`, `POST .../apply`, le WS, ou `?run=`. Redémarrages locaux (pressions scalées) : `GAZFLOW_NOVA_LOCAL_RESTARTS` (défaut **2**).
- **Dataset isolé** : `dataset_id` optionnel sur validate / capacité / compare / N-1 / batch / liste des nominations, **sans** changer le réseau actif de l'UI. `POST /api/network` reste l'action explicite de Camille / `select_network`.
- **Runs NoVa** : chaque validation HTTP ou WS enregistre un `run_id` (registre borné). Workproba relit le compact ; la carte hydrate l'état nodal.
- **Reduced nomination** (`POST /api/nova/nominations/reduced`): mass-balance entries at fixed flow; not a substitute for certification without re-validation.
- The simulation panel and map show **Calcul non résolu** for a non-converged or partial-load steady solve. The map withholds pressure colouring. Individual N-1 cases meeting either condition show **Non résolu**. The NoVa capacity study requires full-load convergence of its baseline before reporting a feasible fraction.
- **GasLib-582 `mild_618`**. Newton may return `NotSolvedLocal`, which can trigger a search with in-repo IPOPT. Read the resulting local verdict for the active model. The historical Pyomo run used the pipe law from before 0.2.0 (§3.1).
- **No systematic `.sol` validation** against external reference solutions.

## 3. Data and validation limits

- The GasLib-11 pressure comparison `test_gaslib_11_vs_reference_solution` is quarantined. The versioned reference was generated by GazFlow. See the [quarantine record](diagnostics/gaslib-11-quarantine.md).
- GasLib-135 (135 nodes): recommended transport demo with continuation preset; steady-state smoke test passes (faer LU stable with component anchoring on fragmented subgraphs).
- For GasLib-582, feasibility of `nomination_mild_618` under the corrected 0.2.0 pipe law remains unestablished. §3.1 records the separate zero-flow probe and historical Pyomo run.
- Flow comparison against external `.sol` references: not yet systematic. **GasLib-11 ZIP (ZIB)** does not ship a `.sol` file ; oracle externe indisponible pour ce réseau (voir `docs/testing/gaslib-11-quarantine.md`).
- PDE transient: monotonicity on single pipe; Y-tree / cycles / regulator; adaptive_dt; **optional external nodal IC** (`initial_pressures` on API/WS) ; optional **`picard_relax`** on API/WS ∈ (0, 1] (défaut solveur 0,35) ; **CI spatiale conduites** (`initial_pipe_states` / TRR154 `edgedata`) = Rust/corpus only (HTTP passe `None`) ; **TRR154 GasLib-11** :
  - The corpus smoke tests cover input parsing, initial-state handling, steady snapshots and short- and long-duration stability. They use $\rho_*\approx 1.02$ fitted to recover the `exit01` scenario flow and project compressor outlet pressures onto GazFlow's catalogue ratios. The cause of the historical pressure gap remains open (audit A-H3). See [TRR154 smoke criteria](validation.md#trr154-gaslib-11-p11-smoke-tests).

### 3.2 Domaine de la composition historique

La façade permet de saisir CH₄, C₂H₆, CO₂, N₂ et H₂ en fractions molaires. Les recettes
de référence gaz H et gaz B à davantage de constituants sont disponibles dans le noyau
et dans le contrat des préréglages. Le solveur de refonte et sa façade partagent GERG-2008.
[Modèle gaz](../../science/model/01-gas.md) · [Contrat des préréglages](../../contracts/gas-presets.json)

### 3.1 GasLib-582 `nomination_mild_618` (Phase VIII, July 2026)

The earlier verdicts in `gaslib-582-compressor-diagnosis.md` (Phases II-VII-bis) stated that sink_88/83/108 are "topologiquement infeasible" / "hydrauliquement non alimentés" with "capacity = 0 même à débit nul". **These verdicts are retracted**: they were artifacts of the solver's boundary handling, not real infeasibility.

Evidence (`scripts/trace_sink_reachability.py` + `compressor_diag --reachability-probe`):

1. **Topological reachability (static, no solver):** all 5 marginal sinks are reachable from high-pressure sources via conductive paths (pipes + shortPipes + passive CVs + compressor bypass). sink_88 is connected to source_14 (pressureMax 86 bar) via 49 hops crossing 2 control valves (CV_17, CV_7); sink_83 via CV_7; sink_108 via CV_16 + CV_7. sink_125 via 1 shortPipe from source_13; sink_122 via 1 shortPipe from source_10.
2. **Zero-demand reachability probe (single anchor source_14 = 86 bar, CVs passive):** sink_88 = 86.10 bar, sink_83 = 86.36 bar, sink_108 = 86.04 bar — all far above their contractual floors (26/21/16 bar). Control valves in passive mode pass pressure (ΔP ≈ 0 at zero flow).
3. **Entry-anchor sensitivity:** anchoring sources at their per-node `pressureMax` (.net, 51-121 bar) instead of a uniform 70 bar flips sink_122 and sink_125 to feasible (85-86 bar vs needs 74/41). The prior "infeasibility" of those two sinks was an anchoring artifact.

**Root cause of the earlier false verdict:** the capacity study anchored multiple pressure nodes simultaneously at conflicting values (slack sink_109 at 51 bar + all sources at 70 bar + scenario hubs) and ran at non-convergence; the resulting low-pressure iterates were misread as a reachability limit. With a single consistent anchor, pressure propagates correctly through the passive CVs.

**Full nomination.** In Phase VIII-bis, IPOPT found a point under full load (about 256 m³/s
to `sink_109`) on the external Pyomo model. That run used the pipe law from before 0.2.0
with $\rho_{\mathrm{eff}} = 50\ \mathrm{kg/m^3}$. Its recorded mass-conservation violation
was at most `2.6e-12`, with a maximum nodal slack of `3.4e-7 Nm³/s` and zero bound violations
on that model. The run is recorded in `scripts/nova/results/mild_618_ipopt_FEASIBLE.log`.
Feasibility under the corrected 0.2.0 model remains unestablished. See [audit A-C9](../../science/audit-2026-12.md#1-constats-critiques).

## 4. Impact on usage

- Suited for **comparative** pipeline and distribution studies on imported or GasLib networks.
- Not a certified real-time operations simulator.
- Critical decisions (safety, contracts, live control) require additional verification and field calibration.

## 5. Recommended evolutions

- Full acoustic / Saint-Venant PDE; tighter cyclic residuals on pathological loops; thermal transients.
- Cv ISA gas choking in Newton; analytic regulator Jacobian.
- Thermal profiles in pipes (soil coupling).
- Outer-loop Re–Q in Newton Jacobian for sub-1 % accuracy.
- Systematic external reference validation (pressure and flow).
- Export edited network as GeoJSON/CSV from UI.
- **NoVa feasibility**. Reassess the full `mild_618` nomination with a reference model using
  the corrected pipe law, and improve the local solver's robustness on transport cases.

## Machines dans le noyau v2

Les machines sont évaluées en régime établi. Le pompage et l'étouffement sont des limites du domaine, et la dynamique de démarrage et d'anti-pompage ne fait pas partie des essais. Le fonctionnement réduit du piston GasLib-582 et le sens de son couple maximal déclaré à zéro attendent une équation documentée. La [fiche piston](../../science/model/piston-gaslib.md) décrit les diagnostics rendus. Les essais électriques de la [fiche entraînements](../../science/model/04a-drives.md) utilisent des équipements synthétiques.

## Transitoire isotherme du noyau v2

Le noyau L6 représente un écoulement monophasique subsonique par le
système isotherme 1D. La dérivée isotherme de l'EOS fixe la célérité et
le plancher du pas de temps. La formulation et la qualification se
limitent aux vitesses éloignées du son, aux conduites intactes et aux
commandes algébriques des organes. Les ruptures de conduite, les chocs
compressibles, le démarrage mécanique des machines et la dynamique de
leurs contrôleurs demandent d'autres modèles. [Équations et maillage](../../science/model/02-pipe.md)

Les références Cha09 et GasLib-11 TRR154 couvrent respectivement les
pressions et débits de Cha09 sur 24 h et l'hydraulique initiale de
GasLib-11 sous ses contraintes actives publiées. Pour le triangle
original, la fermeture thermodynamique et la base massique restent à
documenter. La reproduction indépendante Hafsi présente une incohérence
entre ses paramètres imprimés et les pressions initiales de ses figures.
[Inventaire des références transitoires](../../science/validation/transient/README.md)
