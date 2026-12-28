> English translation. [Archived v1 source](equations.md) preserved verbatim.

# Physical equations - GazFlow

> Core archive 0.2.x. The behaviors and results described correspond to this version.

The [v2 core pipe model](../../science/model/02-pipe.md) describes the steady-state equations and the transient box scheme. The [numerical methods guide](../../science/model/07-numerics.md) presents the steady-state assembly.

See also: `docs/science/limitations.md` for known limits of the model.

## 1. Gas flow in pipes

### 1.1 Darcy-Weisbach equation (gas form)

For a compressible gas in steady-state isothermal flow, the relation between upstream and downstream pressures in a pipe, written with the **standard** volumetric flow $Q_n$, is:

$$ P_1^2 - P_2^2 = \frac{f \cdot L \cdot \rho_n \cdot p_n \cdot Z \cdot T}{Z_n \cdot T_n \cdot D \cdot A^2} \cdot Q_n \cdot |Q_n| $$

Where:

- $P_1$, $P_2$: upstream and downstream **absolute** pressures (Pa)
- $f$: Darcy friction factor (dimensionless)
- $L$: pipe length (m)
- $D$: inner diameter (m)
- $A = \pi D^2 / 4$: cross-section (m²)
- $\rho_n$: gas density at standard conditions ($p_n$ = 1.01325 bar, $T_n$ = 288.15 K)
- $Z$, $Z_n$: compressibility factor at line and standard conditions
- $T$: absolute gas temperature (K)
- $Q_n$: volumetric flow at standard conditions (Nm³/s)

Derivation: $P_1^2 - P_2^2 = 2 P_{\text{moy}} \Delta P$ with Darcy $\Delta P = f \frac{L}{D} \frac{\rho v^2}{2}$ and the line velocity $v = Q_n \rho_n / (\rho A)$, so $P_1^2 - P_2^2 = f L \rho_n^2 P_{\text{moy}} Q_n^2 / (D A^2 \rho(P_{\text{moy}}))$; the gas law $\rho = P \rho_n Z_n T_n / (p_n Z T)$ gives the form above.

### 1.2 Simplified form

Defining the **hydraulic resistance** of the pipe:

$$ K = \frac{f \cdot L \cdot \rho_n \cdot p_n \cdot Z \cdot T}{Z_n \cdot T_n \cdot D \cdot A^2} $$

We get:

$$ P_1^2 - P_2^2 = K \cdot Q \cdot |Q| $$

Hence the flow:

$$ Q = \text{sign}(P_1^2 - P_2^2) \cdot \sqrt{\frac{|P_1^2 - P_2^2|}{K}} $$

With elevation change ($\Delta z = z_2 - z_1$), the code uses:

$$ P_1^2 - P_2^2 = K \cdot Q \cdot |Q| + \Delta G $$

**Pa form** ($P_1$, $P_2$ in Pa):

$$ \Delta G_{\text{Pa}^2} = \rho \cdot g \cdot \Delta z \cdot (P_1 + P_2) $$

**bar form** ($P_1$, $P_2$ in bar) - used in `gravity_dp_sq_bar()`:

$$ \Delta G_{\text{bar}^2} = \frac{\rho \cdot g \cdot \Delta z \cdot (P_1 + P_2)}{10^{5}} $$

The divisor is $10^{5}$ (not $10^{10}$) because $(P_{\text{bar}})^2 = (P_{\text{Pa}} / 10^{5})^2$, so the Pa² term is divided by $10^{10}$ when converting to bar².

($\rho$ at mean pipe pressure, $g = 9.80665$ m/s²). **Status:** ✅ `gravity_dp_sq_bar()`, `pipe_flow_with_gravity()`.

### 1.2b Unit conversion in code: `pipe_resistance_*()`

In the code (`solver/steady_state.rs`), resistance $K$ is expressed in **bar²·s²/m⁶** (so that $P_1^2 - P_2^2$ is directly in bar², with $Q$ in Nm³/s). `pipe_resistance_with_density()` evaluates $f L \rho_{\text{eff}} / (2 D A^2 \cdot 10^{10})$ and the callers pass the effective density of the standard-flow law (`standard_flow_effective_density()`):

$$ \rho_{\text{eff}} = \frac{2\, \rho_n^2\, P_{\text{moy}}[\text{Pa}]}{\rho(P_{\text{moy}})} \quad\Rightarrow\quad K_{\text{bar}^2} = \frac{f \cdot L \cdot \rho_n^2 \cdot P_{\text{moy}}}{D \cdot A^2 \cdot \rho(P_{\text{moy}}) \cdot 10^{10}} $$

which equals §1.2 exactly ($\rho_n$ and $\rho(P)$ from GERG-2008 at the same composition). $K$ is then nearly independent of pressure (it follows $Z(P)$), as expected for a standard-flow formulation. Test: `test_pressure_drop_dimension_consistency` (DN500, 55 km, 160 000 m³/h at 70 bar → 3 to 6 bar loss).

**Correction (November 2026).** Until GazFlow 0.1.0 the code used $\rho_{\text{eff}} = \rho(P_{\text{moy}})$, i.e. the line density with the standard flow. That mixes line and standard volumes and treats Pa as Pa²: pressure losses were **2 000 to 4 000 times too small** at 40–70 bar (a 55 km DN500 pipe carrying 160 000 m³/h lost about 0.002 bar instead of 4–6 bar). Every pressure computed before 0.2.0 on a real transport network is therefore not physically meaningful; scenario comparisons that relied on it must be rerun.

**Friction regime.** The steady solver, IPOPT and the PDE transient share the same law with a turbulent plateau $Re = 10^7$ (Swamee-Jain at $Q = 0$ in the Newton Jacobian). On transport pipes ($Re \approx 10^6$–$10^7$) this underestimates $f$ by at most a few percent; on small, low-flow pipes the error is larger (see `docs/science/limitations.md`).

### 1.3 Friction factor - Swamee-Jain approximation

To avoid implicit solution of Colebrook-White:

$$ f = \frac{0.25}{\left[\log_{10}\left(\frac{\varepsilon/D}{3.7} + \frac{5.74}{Re^{0.9}}\right)\right]^2} $$

Valid for $5000 < Re < 10^8$ and $10^{-6} < \varepsilon/D < 10^{-2}$.

**Implementation status:** ✅ `solver/steady_state.rs::darcy_friction()`

### 1.4 Reynolds number for gas

$$ Re = \frac{\rho \cdot v \cdot D}{\mu} = \frac{4 \cdot \dot{m}}{\pi \cdot D \cdot \mu} $$

For high-pressure natural gas ($P \approx 70$ bar), $Re \approx 10^6 - 10^7$ (fully turbulent) when using actual line velocity. With **normal volumetric flow** $Q_n$ (Nm³/s at 15 °C / 1.01325 bar) as in the solver:

$$ Re = \frac{4 \cdot \rho_n \cdot Q_n}{\pi \cdot D \cdot \mu} $$

where $\rho_n$ is density at standard conditions (not line density).

`pipe_resistance_hydraulic()` supports flow-dependent Reynolds via `reynolds_from_standard_flow()`. The steady-state, IPOPT and PDE solver paths evaluate friction at the fixed turbulent plateau $Re = 10^7$ by passing zero as the flow argument when evaluating pipe resistance.

---

## 2. Gas properties

### 2.1 Equation of state (GERG-2008)

**Status:** ✅ Implemented (MVP+): $\rho(P,T)$ computed in `solver/gas_properties.rs` and injected into pipe resistances (Newton/Jacobi) via segment mean pressure.

Beyond ideal gas, density at pressure $P$ and temperature $T$:

$$ \rho(P, T) = \frac{P \cdot M}{Z(P, T) \cdot R \cdot T} $$

Where:

- $M$ = molar mass of gas (16.04246 g/mol for pure CH₄ on the GERG basis)
- $R$ = gas constant on the GERG-2008 reference basis
- $Z(P, T)$ = compressibility factor

### 2.2 Compressibility factor Z

The legacy solver obtains $Z$ and $\rho$ directly from the core GERG-2008 implementation at the specified absolute temperature, pressure and mole fractions. The adapter maps the five legacy constituents to the core component order, with zero fractions for the other constituents. The same equation is used across the hydrogen range. At 70 bar and 288 K, NIST gives $Z \approx 0.871031$ for pure methane and $Z \approx 0.931013$ for 80 % methane and 20 % hydrogen. [GERG-2008 model and domain](../../science/model/01-gas.md) · [NIST grid](../../science/validation/cases/gerg-nist-grid/oracle.json)

### 2.3 Dynamic viscosity

Where the hydraulic law evaluates dynamic Reynolds, the gas adapter uses the core viscosity model at the GERG-2008 density. The model uses Lee-Gonzalez-Eakin for gas without hydrogen and the one-fluid Lennard-Jones mixture correlation for positive hydrogen fractions. [Viscosity methods and experimental checks](../../science/model/01-gas.md)

### 2.4 Reference states (hydraulics vs calorific values)

Two reference states coexist in the solver; they must not be conflated:

| Quantity | Reference state | Use |
|----------|-----------------|-----|
| Normal flow $Q_n$ (Nm³/s, Nm³/h) | **15 °C**, 1.01325 bar | Hydraulic solver, GasLib, demand profiles |
| Line density $\rho(P_{\text{moy}})$ | GERG-2008 at **288.15 K** (isothermal network) | Pipe resistance, linepack $M = \sum \rho A L$ |
| PCS / PCI (MJ/Nm³) | **0 °C**, 101.325 kPa (ISO 6976, combustion and metering at 0 °C) | Energy indicators, interchangeability |
| Wobbe index | PCS and relative density at **0 °C** (ISO 6976) | Burner interchangeability |

Hydraulic and calorific quantities are therefore reported at different standard temperatures by design. Comparing PCS (0 °C basis) with a volumetric delivery forecast (15 °C basis) requires an explicit conversion if energy balances are needed.

The volumetric ISO 6976 indicators are unavailable when the metering compression factor is at or below 0.9. The API reports this condition with a warning. [Calorific calculation and applicability](../../science/model/calorific-iso6976.md)

At fixed normal flow $Q_n$, gas composition changes the resistance in §1.2b through $\rho_n$, $Z$ and $Z_n$. The active solve paths hold Reynolds fixed as described in §1.4.

---

## 3. Mass conservation at nodes

At each node $i$ of the network, the algebraic sum of flows is zero:

$$ \sum_{j \in \text{neighbors}(i)} Q_{ij} + d_i = 0 $$

Where $d_i$ is the flow injected (source > 0) or withdrawn (sink < 0) at node $i$.

**Implementation convention:** In the code, $Q_{ij} > 0$ means flow from $i$ to $j$. The residual $F_i = \sum Q_{\text{in}} - \sum Q_{\text{out}} + d_i$.

**Status:** ✅ Implemented and tested (Y-network test: conservation < 1e-4).

---

## 4. Equation system and solution

### 4.1 Nodal formulation

Variables: squared pressures $\pi_i = P_i^2$ at each node.

For each node $i$ not fixed in pressure, the residual equation is:

$$ F_i(\boldsymbol{\pi}) = \sum_{j \in \text{neighbors}(i)} \text{sign}(\pi_i - \pi_j) \cdot \sqrt{\frac{|\pi_i - \pi_j|}{K_{ij}}} + d_i = 0 $$

### 4.2 Method A: Diagonal Newton-Raphson (Jacobi) ✅

Diagonal approximation of the Jacobian. Simple and robust.

Linearised conductance:

$$ g_{ij} = \frac{1}{2\sqrt{K_{ij} \cdot |\pi_i - \pi_j|}} $$

Diagonal Jacobian:

$$ J_{ii} = -\sum_{j} g_{ij} $$

Update:

$$ \Delta\pi_i = \frac{F_i}{\sum_j g_{ij}} \quad (\text{with relaxation } \alpha = 0.8) $$

**Advantages:** No matrix inversion, very fast per iteration. **Drawbacks:** Slow convergence (linear), may need many iterations.

**Status:** ✅ Implemented, converges on 2-node and Y-network.

### 4.3 Method B: Full Newton-Raphson (faer) ✅

The full Jacobian $\mathbf{J}$ is a **sparse** matrix (non-zero only for node pairs connected by a pipe).

Off-diagonal elements ($i \neq j$, pipe between $i$ and $j$):

$$ J_{ij} = \frac{\partial F_i}{\partial \pi_j} = g_{ij} $$

Diagonal elements:

$$ J_{ii} = \frac{\partial F_i}{\partial \pi_i} = -\sum_{j \in \text{neighbors}(i)} g_{ij} $$

Solution via sparse LU decomposition (`faer::sparse::SparseLU`):

$$ \mathbf{J} \cdot \Delta\boldsymbol{\pi} = -\mathbf{F} $$

$$ \boldsymbol{\pi}^{(k+1)} = \boldsymbol{\pi}^{(k)} + \alpha \cdot \Delta\boldsymbol{\pi} $$

**Advantages:** Quadratic convergence (very fast, ~5–10 iterations). **Drawbacks:** Matrix assembly and factorisation at each iteration.

**Parallelisation:** Jacobian assembly is parallelisable via Rayon. Sparse LU factorisation is internally parallelised by faer.

**Line search (backtracking) ✅:** Essential for robustness of full Newton. Algorithm:

1. Compute direction $\Delta\boldsymbol{\pi}$ via LU solve.
2. Try $\alpha = 1$. If $\|\mathbf{F}^{(k+1)}\|_\infty > \|\mathbf{F}^{(k)}\|_\infty$, halve $\alpha$ and retry (max 5 halvings).
3. If no $\alpha$ reduces the residual, fallback to Jacobi for that iteration.

This ensures global convergence even far from the solution (uniform pressure initialisation, ill-conditioned Jacobian in early iterations).

### 4.4 Non-dimensionalisation ✅

For numerical stability on large networks, non-dimensionalise variables:

$$ \hat{\pi}_i = \frac{\pi_i}{\pi_{ref}}, \quad \hat{Q} = \frac{Q}{Q_{ref}}, \quad \hat{K} = \frac{K \cdot Q_{ref}^2}{\pi_{ref}} $$

With $\pi_{ref} = P_{source}^2$ and $Q_{ref} = \max(|d_i|)$.

**Implementation:**

- common scaling `NondimScaling` in `solver/steady_state.rs`;
- flow/conductance computed via non-dimensional variables (`flow_and_conductance`);
- this path used in Jacobi and hybrid Newton solvers.

### 4.5 Convergence

- Stopping criterion: $\|\mathbf{F}\|_\infty < \varepsilon$ (e.g. $\varepsilon = 10^{-4}$).
- Under-relaxation: $\alpha \in (0, 1]$, adaptive if oscillations detected.
- Initialisation: uniform pressures, then warm-start from previous result.
- **Line search** (full Newton): if $\|\mathbf{F}^{(k+1)}\| > \|\mathbf{F}^{(k)}\|$, halve $\alpha$ and retry.

### 4.6 Regulating components (P8) ✅ MVP

**Expander / setpoint regulator downstream** - target behavior:

$$ P_{\text{aval}} = P_{\text{consigne}} \quad \text{si} \quad P_{\text{amont}} \ge P_{\text{consigne}} + \Delta P_{\min} $$

Otherwise **bypass** (quasi-transparent connection, without imposing the setpoint).

**Active/bypass switching:** $P_{\text{amont}}$ is read on a **reference solution** where all regulators are in bypass (connections with low loss). In active mode, the connection remains quasi-transparent and the downstream node is treated as a **slack** at $P_{\text{consigne}}$; thus, $P_{\text{amont}}$ cannot be derived from this final solution (otherwise $P_{\text{amont}} \approx P_{\text{consigne}}$ and false bypass).

Hysteresis: activated if $P_{\text{amont}} \ge P_{\text{requis}}$; deactivated from active state if $P_{\text{amont}} < P_{\text{requis}} - 0{,}05\,\Delta P_{\min}$, with

$$ P_{\text{requis}} = P_{\text{consigne}} + \Delta P_{\min} + \rho\, g\, (z_{\text{aval}} - z_{\text{amont}}) $$

($\rho = \rho(P_{\text{consigne}}, T_{\text{défaut}})$ via gas composition; pressures in bar at nodes). On descent, $P_{\text{requis}}$ may be $< P_{\text{consigne}}$; bounded below by $10^{-6}$ bar for numerical stability.

**MVP Physical Assumptions:** isothermal expansion (no Joule–Thomson effect); active connection with negligible loss (no $\Delta P_{\min}$ imposed on the arc in active mode); $C_v$ ISA calibrated via effective diameter, not using full gas equation.

**Regulation Valve (Cv) - ISA target:**

$$ Q = C_v \cdot N \cdot Y \cdot \sqrt{\frac{x \cdot P_1}{\rho_1}}, \quad x = \frac{P_1 - P_2}{P_1} $$

**MVP Implementation:** effective conductance $\propto C_v \cdot (\text{ouverture}/100)$; in law $K Q|Q| = \Delta\pi$, $K \propto 1/(C_v \cdot \text{ouverture})^2$ → effective diameter $D_{\text{eff}} \propto \sqrt{C_v \cdot \text{ouverture}}$. Opening 0 %: arc excluded from the graph.

**Delivery Terminal:** setpoint $P_{\text{consigne}}$ (regulation) distinct from contractual minimum $P_{\min,\text{livr}}$ (post-hoc verification, warning if $P_{\text{aval}} < P_{\min}$).

**Implementation status:** `solver/regulator.rs`, `effective_pipe_geometry()`, external loop in `solve_steady_state_with_progress`.

---

## 4.7 Demand profiles (P9)

**Units:** normal volumetric flow (Nm³/h, Nm³/s) at standard conditions (15 °C, 1.01325 bar), consistent with the hydraulic solver and GasLib.

Thermosensitivity (French distributor linear model, as used for delivery-point forecasting):

$$ Q_{\mathrm{chauff}}(T_{\mathrm{ext}}) = \min\!\bigl(\alpha \max(0,\; T_{\mathrm{seuil}} - T_{\mathrm{ext}}),\; Q_{\mathrm{chauff,max}}\bigr) $$

$$ Q_{\mathrm{ref}}(T_{\mathrm{ext}}) = Q_0 + Q_{\mathrm{chauff}}(T_{\mathrm{ext}}) \quad [\mathrm{Nm}^3/\mathrm{h}] $$

$Q_{\mathrm{ref}}$ is the **mean hourly flow** at the given outdoor temperature (not the peak hour). $Q_0$ is base load (DHW, cooking, continuous process); heating is zero when $T_{\mathrm{ext}} \ge T_{\mathrm{seuil}}$ (typically 17 °C in distributor models, zones H1–H2). Preset categories target **aggregated delivery / offtake nodes** on a transmission or distribution network, not individual end customers.

**Category presets:** residential (thermosensitive, evening peaks); tertiary (lower $\alpha$, weekday occupation profile); industrial ($\alpha \approx 0$, flat profile).

Daily modulation:

$$ Q_h = Q_{\mathrm{ref}}(T_{\mathrm{ext}})\, m_h, \qquad m_h = \frac{w_h^+}{\bar w}, \quad \bar w = \frac{1}{24}\sum_k w_k, \quad w_h^+ = \max(0, w_h), $$

$$ s_h = \frac{w_h^+}{\sum_k w_k^+}, \qquad m_h = 24\, s_h \quad \text{when } w_k \ge 0 \;\forall k. $$

Then $\frac{1}{24}\sum_h Q_h = Q_{\mathrm{ref}}$ (conservation of hourly average flow rate).

$$ d_h = -\frac{Q_h}{3600} \quad [\mathrm{Nm}^3/\mathrm{s}] \text{ (withdrawal)}. $$

Outdoor temperature $T_{\mathrm{ext}}$ does **not** modify gas temperature in pipes (isothermal network). One scalar $T_{\mathrm{ext}}$ applies to all profile nodes per step.

**Timeseries (quasi-steady):** each hour solves a full steady-state; transient pipe dynamics are ignored. Warm-start uses the previous converged pressure field when $\sum_i|d_i-d_i^{\mathrm{prev}}|/\sum_i|d_i^{\mathrm{prev}}| \le 3$; on Newton failure, a cold restart is attempted.

**Implementation:** `solver/demand.rs`, `resolve_demands`, `solver/timeseries.rs`.

### 4.7b Transient PDE storage (MVP) ✅

On an isothermal pipe cell, the storage approximation balances normal volumetric flows $Q$ (Nm³/s) at its faces.

$$ A\,\Delta x\,\frac{\partial\rho}{\partial P}\,\frac{\partial P}{\partial t} = \rho_n\,(Q_{\mathrm{in}}-Q_{\mathrm{out}}) $$

Storage capacitance used by the implicit Euler step (`storage_capacitance_nm3_per_bar`):

$$ C = \frac{A\,\Delta x}{\rho_n}\,\frac{\partial\rho}{\partial P} \quad [\mathrm{Nm}^3/\mathrm{bar}] $$

The reference density $\rho_n$ is evaluated at 15 °C and 1.01325 bar. PDE linepack sums $\rho(P_i)\,A\,\Delta x$ over the cells of active pipes.

Segment conductance (quasi-steady coupling $Q \approx G\,\Delta P$, $\Delta P$ in bar):

$$ G = \frac{2 P_{\mathrm{ref}}}{R \sqrt{Q_{\mathrm{prev}}^2 + \varepsilon^2}} \quad [\mathrm{Nm}^3/(\mathrm{s}\cdot\mathrm{bar})], \quad \varepsilon = 10^{-3}\ \mathrm{Nm}^3/\mathrm{s} $$

**Implementation:** `solver/transient/system.rs`, `solver/transient/linepack.rs`.

#### Parabolic finite-volume scheme (implicit Euler)

All cells $i = 0 \ldots n-1$ are storage cells. The cell-wise discrete continuity:

$$ C_i \frac{P_i^{n+1} - P_i^n}{\Delta t} = Q_{i-1/2} - Q_{i+1/2}, \quad Q_{j-1/2} = G_j (P_{\mathrm{left}} - P_{\mathrm{right}}) $$

**Upstream BC** (Dirichlet pressure on the boundary, not a cell): $P_{\mathrm{left}} = P_{\mathrm{source}}$ for $Q_{-1/2} = G_0 (P_{\mathrm{source}} - P_0)$.

**Downstream BC**: $Q_{n-1/2,\mathrm{out}} = -\dot V_{\mathrm{sink}}$ (imposed normal flow, positive downstream if withdrawal).

Cell $0$ ($n > 1$): $(1 + \alpha_0 + \alpha_1) P_0 - \alpha_1 P_1 = P_0^n + \alpha_0 P_{\mathrm{source}}$, with $\alpha_0 = \Delta t\, G_0 / C_0$, $\alpha_1 = \Delta t\, G_1 / C_0$.

Cellule unique ($n = 1$) : $(1 + \alpha_0) P_0 = P_0^n + \alpha_0 P_{\mathrm{source}} + (\Delta t / C_0)\,\dot V_{\mathrm{sink}}$.

Last cell ($n > 1$): $-\alpha_{\mathrm{left}} P_{n-2} + (1 + \alpha_{\mathrm{left}}) P_{n-1} = P^n + (\Delta t / C)\,\dot V_{\mathrm{sink}}$.

After solution: $Q_0 = G_0 (P_{\mathrm{source}} - P_0)$, $Q_i = G_i (P_{i-1} - P_i)$ for $i = 1 \ldots n-1$, $Q_n = -\dot V_{\mathrm{sink}}$.

The model is parabolic because it uses an algebraic momentum closure. The scheme advances storage using $C(P_{\mathrm{old}})\Delta P$ and reports linepack from cell densities. The cumulative mass balance $\Delta M \approx \rho_n \int (Q_{\mathrm{in}} - Q_{\mathrm{out}})\, dt$ is approximate, with a 5 % relative tolerance in `test_pde_mass_balance_integrated` (audit A-M20).

---

### 4.8 NoVa feasibility - bounded local solver (Phase VIII) ✅

The **validation of nominations** (NoVa) problem asks: given a nomination (fixed nodal flow balances $d_i$), does there exist a setting of the active elements and a pressure/flow state satisfying all bounds $P_i \in [P_i^{\min}, P_i^{\max}]$? This is a non-convex feasibility problem (Pfetsch et al., ZIB-Report 12-41). GazFlow implements a **local** feasibility search, opt-in via `GAZFLOW_NOVA_FEASIBILITY=1`.

#### Formulation

Decision / state variables:
- Squared pressures $\pi_i = P_i^2$ at every node (entries included).
- Compressor ratios $r_k \in [1, r_k^{\max}]$ (decision variables, hard coupling $P_{\text{out}}^2 = r_k^2 P_{\text{in}}^2$).
- Control-valve setpoints $s_j \in [P_{\text{out},j}^{\min}, P_{\text{out},j}^{\max}]$ (decision variables).

Constraints:
1. **Mass conservation** at every non-fixed node: $F_i(\boldsymbol{\pi}) = \sum_j Q_{ij}(\boldsymbol{\pi}) + d_i = 0$ (§4.1).
2. **Pressure bounds** (native `.net` `[pressureMin, pressureMax]` for all nodes, plus scenario contract envelopes): enforced as a **soft penalty** added to the nodal residual: $$ F_i \mathrel{+}= w \cdot \big[\max(0, P_i^{\min} - P_i) + \max(0, P_i - P_i^{\max})\big] $$ with Jacobian contribution $\partial F_i / \partial \pi_i = -w/(2 P_i)$ when active. Weight $w$ = `GAZFLOW_NOVA_NATIVE_PENALTY_WEIGHT` (default = scenario penalty weight).
3. **Gauge reference**: the pressure level is pinned by the scenario slack (one fixed-pressure node). Entries are **free** within their `.net` bounds (no transport anchor); their flow is fixed by the nomination.

#### Outer loops

The active-element decisions are adjusted by the existing outer loops between Newton solves:
- compressors: `solve_with_compressor_map` (decision mode, `GAZFLOW_COMPRESSOR_DECISION_VARIABLES`);
- control valves: `solve_with_control_valve_decision_loop` (`GAZFLOW_CONTROL_VALVE_DECISION_VARIABLES`), or soft-setpoint penalty in-Newton (`GAZFLOW_CONTROL_VALVE_SOFT_SETPOINT`).

#### Feasibility verdict

`nova_feasibility_report` evaluates the solution against every node's bounds:

| Cause | Condition | Meaning |
|------|-----------|---------|
| `Feasible` | converged ($\|F\|_\infty < \varepsilon$) **and** no bound violation > 0.05 bar | local feasible point found |
| `BoundViolation` | converged but some node outside its bounds | solved but infeasible under current decision settings |
| `NotSolvedLocal` | not converged | local solver could not find a feasible point |

**Methodological honesty (per Pfetsch et al.):** a local solver can confirm feasibility (`Feasible`) but **cannot prove infeasibility**. `BoundViolation` and `NotSolvedLocal` mean "not solved to feasibility locally", **not** "infeasible". A definitive infeasibility verdict requires a global solver (SCIP/Couenne/BARON).

**Historical Pyomo benchmark (Phase VIII-bis, July 2026).** The external Pyomo model in `scripts/nova/nova_pyomo.py` uses the pipe resistance from before 0.2.0 with fixed $\rho_{\mathrm{eff}} = 50\ \mathrm{kg/m^3}$ for the logged run (audit A-C9). IPOPT found a point for the full `nomination_mild_618` under that model. Feasibility under the corrected law in §1.2b remains unestablished. The product can escalate a local Newton miss to IPOPT on the in-repo model (`nlp-ipopt`, `GAZFLOW_NOVA_IPOPT_ESCALATION=on-notsolved`).

**Implementation:** `solver/newton.rs` (`PressureBoundContext::from_network_nova`), `gaslib/scenario.rs` (`nova_feasibility_enabled`, entry-anchor bypass), `solver/nova_diagnostics.rs` (`nova_feasibility_report`). Bench: `phase-viii-nova` tag. External model: `scripts/nova/{nova_pyomo.py,Dockerfile}`, log `scripts/nova/results/mild_618_ipopt_FEASIBLE.log`. Warm-start hook for the in-repo solver: `GAZFLOW_INITIAL_PRESSURES_FILE` (JSON `{node_id: pressure_bar}`) in `compressor_diag`, threaded through `solve_with_mass_balance_refinement`; used in the Phase VIII-ter convergence investigation (see `docs/science/validation.md`).

---

## 5. MVP assumptions and current model status

| Feature                           | Status        | Notes |
| --------------------------------- | ------------- | ----- |
| Compressibility Z (GERG-2008)     | ✅ implemented | NIST reference model through the core |
| Density $\rho(P,T)$               | ✅ implemented | Gas composition and selected EOS |
| Dynamic viscosity (Lee-Gonzalez)  | ✅ implemented | SPE-1340-PA |
| Flow-dependent Re                 | Helper only | Available in `pipe_resistance_hydraulic` with a nonzero flow |
| Re on solver paths               | Fixed at $10^7$ | Steady, IPOPT and PDE resistance calculations |
| Uniform temperature 288 K         | ✅ implemented | Thermal profile ⬜ |
| Gravity $\rho g \Delta h$         | ✅ implemented | §1.2 |
| Multi-component gas (G20 default) | ✅ implemented | `GasComposition` |
| Compressors (MVP uplift)          | ✅ implemented | Enthalpic model ⬜ |
| Steady state                      | ✅ implemented | - |
| Transient PDE (1D isothermal, parabolic) | 🟨 MVP | Finite volumes on trees and cycles, algebraic equipment and TRR154 smoke tests |
| Hybrid Newton + Jacobi fallback   | ✅ implemented | `newton.rs` |
| Regulators / pressure regulators (P8)     | ✅ MVP         | Boucle externe + slack aval |
| Vannes Cv (P8)                    | 🟨 MVP         | $D_{\text{eff}} \propto \sqrt{C_v \cdot \text{ouverture}}$ |
| Demand profiles (P9)           | ✅ MVP         | §4.7 thermo + profil journalier |
| Fixed $\rho_{\text{eff}}=50$ legacy | 🟨 test only | `pipe_resistance()` baseline |

---

## 5b. GasLib-11 pressure reference

The GasLib-11 archive contains network and scenario inputs. The versioned pressure reference for T9 came from GazFlow, and the historical 0.000 % result measured agreement with the solver's own output. The 5 % check is quarantined pending an independent reference. See the [quarantine record](diagnostics/gaslib-11-quarantine.en.md) and [validation protocol](validation.en.md).

---

## 6. References

- Osiadacz, A.J. (1987). *Simulation and Analysis of Gas Networks*. Gulf Publishing.
- Ríos-Mercado, R.Z., Borraz-Sánchez, C. (2015). Optimization problems in natural gas transportation systems. *Applied Energy*, 147, 536-555.
- Schmidt, M. et al. (2017). GasLib - A Library of Gas Network Instances. *Data*, 2(4), 40.
- Swamee, P.K., Jain, A.K. (1976). Explicit equations for pipe-flow problems. *ASCE J. Hydraulic Division*, 102(5), 657-664.
- Papay, J. (1968). A termelestechnologiai parameterek valtozasa a gaztelepek muvelese soran. *OGIL Muszaki Tudomanyos Kozlemenyek*, Budapest.
- Lee, A.L., Gonzalez, M.H., Eakin, B.E. (1966). The viscosity of natural gases. *JPT*, 18(8), 997-1000.
