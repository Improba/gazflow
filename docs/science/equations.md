# Physical equations — GazFlow

See also: `docs/science/limitations.md` for known limits of the model.

## 1. Gas flow in pipes

### 1.1 Darcy-Weisbach equation (gas form)

For a compressible gas in steady-state isothermal flow, the relation between upstream and downstream pressures in a pipe, written with the **standard** volumetric flow $Q_n$, is:

$$
P_1^2 - P_2^2 = \frac{f \cdot L \cdot \rho_n \cdot p_n \cdot Z \cdot T}{Z_n \cdot T_n \cdot D \cdot A^2} \cdot Q_n \cdot |Q_n|
$$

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

$$
K = \frac{f \cdot L \cdot \rho_n \cdot p_n \cdot Z \cdot T}{Z_n \cdot T_n \cdot D \cdot A^2}
$$

We get:

$$
P_1^2 - P_2^2 = K \cdot Q \cdot |Q|
$$

Hence the flow:

$$
Q = \text{sign}(P_1^2 - P_2^2) \cdot \sqrt{\frac{|P_1^2 - P_2^2|}{K}}
$$

With elevation change ($\Delta z = z_2 - z_1$), the code uses:

$$
P_1^2 - P_2^2 = K \cdot Q \cdot |Q| + \Delta G
$$

**Pa form** ($P_1$, $P_2$ in Pa):

$$
\Delta G_{\text{Pa}^2} = \rho \cdot g \cdot \Delta z \cdot (P_1 + P_2)
$$

**bar form** ($P_1$, $P_2$ in bar) — used in `gravity_dp_sq_bar()`:

$$
\Delta G_{\text{bar}^2} = \frac{\rho \cdot g \cdot \Delta z \cdot (P_1 + P_2)}{10^{5}}
$$

The divisor is $10^{5}$ (not $10^{10}$) because $(P_{\text{bar}})^2 = (P_{\text{Pa}} / 10^{5})^2$, so the Pa² term is divided by $10^{10}$ when converting to bar².

($\rho$ at mean pipe pressure, $g = 9.80665$ m/s²). **Status:** ✅ `gravity_dp_sq_bar()`, `pipe_flow_with_gravity()`.

### 1.2b Unit conversion in code: `pipe_resistance_*()`

In the code (`solver/steady_state.rs`), resistance $K$ is expressed in **bar²·s²/m⁶** (so that $P_1^2 - P_2^2$ is directly in bar², with $Q$ in Nm³/s). `pipe_resistance_with_density()` evaluates $f L \rho_{\text{eff}} / (2 D A^2 \cdot 10^{10})$ and the callers pass the effective density of the standard-flow law (`standard_flow_effective_density()`):

$$
\rho_{\text{eff}} = \frac{2\, \rho_n^2\, P_{\text{moy}}[\text{Pa}]}{\rho(P_{\text{moy}})}
\quad\Rightarrow\quad
K_{\text{bar}^2} = \frac{f \cdot L \cdot \rho_n^2 \cdot P_{\text{moy}}}{D \cdot A^2 \cdot \rho(P_{\text{moy}}) \cdot 10^{10}}
$$

which equals §1.2 exactly ($\rho_n$ and $\rho(P)$ from the same Papay + composition law). $K$ is then nearly independent of pressure (it follows $Z(P)$), as expected for a standard-flow formulation. Test: `test_pressure_drop_dimension_consistency` (DN500, 55 km, 160 000 m³/h at 70 bar → 3 to 6 bar loss).

**Correction (November 2026).** Until GazFlow 0.1.0 the code used $\rho_{\text{eff}} = \rho(P_{\text{moy}})$, i.e. the line density with the standard flow. That mixes line and standard volumes and treats Pa as Pa²: pressure losses were **2 000 to 4 000 times too small** at 40–70 bar (a 55 km DN500 pipe carrying 160 000 m³/h lost about 0.002 bar instead of 4–6 bar). Every pressure computed before 0.2.0 on a real transport network is therefore not physically meaningful; scenario comparisons that relied on it must be rerun.

**Friction regime.** The steady solver, IPOPT and the PDE transient share the same law with a turbulent plateau $Re = 10^7$ (Swamee-Jain at $Q = 0$ in the Newton Jacobian). On transport pipes ($Re \approx 10^6$–$10^7$) this underestimates $f$ by at most a few percent; on small, low-flow pipes the error is larger (see `docs/science/limitations.md`).

### 1.3 Friction factor — Swamee-Jain approximation

To avoid implicit solution of Colebrook-White:

$$
f = \frac{0.25}{\left[\log_{10}\left(\frac{\varepsilon/D}{3.7} + \frac{5.74}{Re^{0.9}}\right)\right]^2}
$$

Valid for $5000 < Re < 10^8$ and $10^{-6} < \varepsilon/D < 10^{-2}$.

**Implementation status:** ✅ `solver/steady_state.rs::darcy_friction()`

### 1.4 Reynolds number for gas

$$
Re = \frac{\rho \cdot v \cdot D}{\mu} = \frac{4 \cdot \dot{m}}{\pi \cdot D \cdot \mu}
$$

For high-pressure natural gas ($P \approx 70$ bar), $Re \approx 10^6 - 10^7$ (fully turbulent) when using actual line velocity. With **normal volumetric flow** $Q_n$ (Nm³/s at 15 °C / 1,01325 bar) as in the solver:

$$
Re = \frac{4 \cdot \rho_n \cdot Q_n}{\pi \cdot D \cdot \mu}
$$

where $\rho_n$ is density at standard conditions (not line density).

**Implementation status:** ✅ `reynolds_from_standard_flow()` in `gas_properties.rs`; used in `pipe_resistance_hydraulic()` when $|Q| > 0$. The Newton Jacobian uses $Re = 10^7$ when $Q = 0$ (turbulent plateau, numerical stability).

---

## 2. Gas properties

### 2.1 Equation of state (simplified BWRS)

**Status:** ✅ Implemented (MVP+): $\rho(P,T)$ computed in `solver/gas_properties.rs` and injected into pipe resistances (Newton/Jacobi) via segment mean pressure.

Beyond ideal gas, density at pressure $P$ and temperature $T$:

$$
\rho(P, T) = \frac{P \cdot M}{Z(P, T) \cdot R \cdot T}
$$

Where:

- $M$ = molar mass of gas (16.04 g/mol for pure CH₄)
- $R$ = 8.314 J/(mol·K)
- $Z(P, T)$ = compressibility factor

### 2.2 Compressibility factor Z

Papay approximation (simple, sufficient for MVP+):

$$
Z = 1 - \frac{3.52 \cdot P_r}{10^{0.9813 \cdot T_r}} + \frac{0.274 \cdot P_r^2}{10^{0.8157 \cdot T_r}}
$$

With $P_r = P / P_c$ and $T_r = T / T_c$ (pseudo-criticals from **Kay's mixing rule** on les composants, puis Papay). Pour CH₄ pur : $P_c = 46.0$ bar, $T_c = 190.6$ K.

At 70 bar and 288 K: $Z \approx 0.87$.

### 2.3 Dynamic viscosity

Lee-Gonzalez-Eakin correlation:

$$
\mu = 10^{-4} \cdot K_\mu \cdot \exp\left(X_\mu \cdot \rho^{Y_\mu}\right)
$$

For the MVP, constant value: $\mu = 1.1 \times 10^{-5}$ Pa·s (legacy).

**Implementation status:** ✅ Lee-Gonzalez-Eakin (SPE-1340-PA) in `gas_properties.rs::lee_gonzalez_eakin_viscosity_pa_s()` — temperature in °R, $Y = 2.4 - 0.2X$, factor $10^{-4}$ ; repli limite diluée si $\rho < 0.1\ \text{kg/m}^3$.

### 2.4 Reference states (hydraulics vs calorific values)

Two reference states coexist in the solver; they must not be conflated:

| Quantity | Reference state | Use |
|----------|-----------------|-----|
| Normal flow $Q_n$ (Nm³/s, Nm³/h) | **15 °C**, 1,01325 bar | Hydraulic solver, GasLib, demand profiles |
| Line density $\rho(P_{\text{moy}})$ | Papay + Kay at **288,15 K** (isothermal network) | Pipe resistance, linepack $M = \sum \rho A L$ |
| PCS / PCI (MJ/Nm³) | **0 °C**, 101,325 kPa (ISO 6976 component tables, ideal mixing) | Energy indicators, interchangeability |
| Wobbe index | PCS at 0 °C; relative density $d = M_{\text{gas}}/M_{\text{air}}$ at **15 °C** (EN 437) | Burner interchangeability |

Hydraulic and calorific quantities are therefore reported at different standard temperatures by design. Comparing PCS (0 °C basis) with a volumetric delivery forecast (15 °C basis) requires an explicit conversion if energy balances are needed.

**H₂ blends:** Papay + Kay for classical natural gas (H₂ ≲ 15 %). On $H_2\in[15\,\%,\,25\,\%]$ the solver applies an **engineering C¹ blend** of $Z_{\mathrm{Papay}}$ and $Z_{\mathrm{PR78}}$ (smoothstep weight) so $\rho(H_2)$ stays continuous — **not** a thermodynamic mixing rule. Above 25 % H₂: **PR-78**; above ~50 % H₂: **GERG-2008** (`aga8` / NIST port, 5 GazFlow components mapped into the 21-component mixture, unused species at 0) with PR-78 fallback if the density iteration fails. The API returns an informational warning on the active EOS / blend band.

At fixed normal flow $Q_n$, Reynolds based on $\rho_{\mathrm{std}}$ and $\mu(P_{\mathrm{ligne}})$ **decreases** when H₂ is added (lower standard density dominates over lower viscosity); turbulent regime is nevertheless maintained and total $\Delta P_{\mathrm{friction}}$ still drops because $\rho(P_{\mathrm{moy}})$ in the resistance term decreases faster than $f(Re)$ adjusts.

---

## 3. Mass conservation at nodes

At each node $i$ of the network, the algebraic sum of flows is zero:

$$
\sum_{j \in \text{neighbors}(i)} Q_{ij} + d_i = 0
$$

Where $d_i$ is the flow injected (source > 0) or withdrawn (sink < 0) at node $i$.

**Implementation convention:** In the code, $Q_{ij} > 0$ means flow from $i$ to $j$. The residual $F_i = \sum Q_{\text{in}} - \sum Q_{\text{out}} + d_i$.

**Status:** ✅ Implemented and tested (Y-network test: conservation < 1e-4).

---

## 4. Equation system and solution

### 4.1 Nodal formulation

Variables: squared pressures $\pi_i = P_i^2$ at each node.

For each node $i$ not fixed in pressure, the residual equation is:

$$
F_i(\boldsymbol{\pi}) = \sum_{j \in \text{neighbors}(i)} \text{sign}(\pi_i - \pi_j) \cdot \sqrt{\frac{|\pi_i - \pi_j|}{K_{ij}}} + d_i = 0
$$

### 4.2 Method A: Diagonal Newton-Raphson (Jacobi) ✅

Diagonal approximation of the Jacobian. Simple and robust.

Linearised conductance:

$$
g_{ij} = \frac{1}{2\sqrt{K_{ij} \cdot |\pi_i - \pi_j|}}
$$

Diagonal Jacobian:

$$
J_{ii} = -\sum_{j} g_{ij}
$$

Update:

$$
\Delta\pi_i = \frac{F_i}{\sum_j g_{ij}} \quad (\text{with relaxation } \alpha = 0.8)
$$

**Advantages:** No matrix inversion, very fast per iteration. **Drawbacks:** Slow convergence (linear), may need many iterations.

**Status:** ✅ Implemented, converges on 2-node and Y-network.

### 4.3 Method B: Full Newton-Raphson (faer) ✅

The full Jacobian $\mathbf{J}$ is a **sparse** matrix (non-zero only for node pairs connected by a pipe).

Off-diagonal elements ($i \neq j$, pipe between $i$ and $j$):

$$
J_{ij} = \frac{\partial F_i}{\partial \pi_j} = g_{ij}
$$

Diagonal elements:

$$
J_{ii} = \frac{\partial F_i}{\partial \pi_i} = -\sum_{j \in \text{neighbors}(i)} g_{ij}
$$

Solution via sparse LU decomposition (`faer::sparse::SparseLU`):

$$
\mathbf{J} \cdot \Delta\boldsymbol{\pi} = -\mathbf{F}
$$

$$
\boldsymbol{\pi}^{(k+1)} = \boldsymbol{\pi}^{(k)} + \alpha \cdot \Delta\boldsymbol{\pi}
$$

**Advantages:** Quadratic convergence (very fast, ~5–10 iterations). **Drawbacks:** Matrix assembly and factorisation at each iteration.

**Parallelisation:** Jacobian assembly is parallelisable via Rayon. Sparse LU factorisation is internally parallelised by faer.

**Line search (backtracking) ✅:** Essential for robustness of full Newton. Algorithm:

1. Compute direction $\Delta\boldsymbol{\pi}$ via LU solve.
2. Try $\alpha = 1$. If $\|\mathbf{F}^{(k+1)}\|_\infty > \|\mathbf{F}^{(k)}\|_\infty$, halve $\alpha$ and retry (max 5 halvings).
3. If no $\alpha$ reduces the residual, fallback to Jacobi for that iteration.

This ensures global convergence even far from the solution (uniform pressure initialisation, ill-conditioned Jacobian in early iterations).

### 4.4 Non-dimensionalisation ✅

For numerical stability on large networks, non-dimensionalise variables:

$$
\hat{\pi}_i = \frac{\pi_i}{\pi_{ref}}, \quad \hat{Q} = \frac{Q}{Q_{ref}}, \quad \hat{K} = \frac{K \cdot Q_{ref}^2}{\pi_{ref}}
$$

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

### 4.6 Organes de régulation (P8) ✅ MVP

**Détendeur / régulateur à consigne aval** — comportement cible :

$$
P_{\text{aval}} = P_{\text{consigne}} \quad \text{si} \quad P_{\text{amont}} \ge P_{\text{consigne}} + \Delta P_{\min}
$$

Sinon **bypass** (liaison quasi transparente, sans imposer la consigne).

**Commutation actif/bypass :** $P_{\text{amont}}$ est lu sur une **résolution de référence** où tous les régulateurs sont en bypass (liaisons à faible perte). En mode actif, la liaison reste quasi transparente et le nœud aval est traité comme **slack** à $P_{\text{consigne}}$ ; on ne peut donc pas déduire $P_{\text{amont}}$ de cette solution finale (sinon $P_{\text{amont}} \approx P_{\text{consigne}}$ et faux bypass).

Hystérésis : activation si $P_{\text{amont}} \ge P_{\text{requis}}$ ; désactivation depuis actif si $P_{\text{amont}} < P_{\text{requis}} - 0{,}05\,\Delta P_{\min}$, avec

$$
P_{\text{requis}} = P_{\text{consigne}} + \Delta P_{\min} + \rho\, g\, (z_{\text{aval}} - z_{\text{amont}})
$$

($\rho = \rho(P_{\text{consigne}}, T_{\text{défaut}})$ via la composition du gaz ; pressions en bar aux nœuds). En descente, $P_{\text{requis}}$ peut être $< P_{\text{consigne}}$ ; borné inférieurement à $10^{-6}$ bar pour la stabilité numérique.

**Hypothèses physiques MVP :** détente isotherme (pas de Joule–Thomson) ; liaison active quasi sans perte (pas de $\Delta P_{\min}$ imposée sur l'arc en mode actif) ; $C_v$ ISA calibré via diamètre effectif, pas formule gaz complète.

**Vanne de régulation (Cv)** — cible ISA :

$$
Q = C_v \cdot N \cdot Y \cdot \sqrt{\frac{x \cdot P_1}{\rho_1}}, \quad x = \frac{P_1 - P_2}{P_1}
$$

**MVP implémenté :** conductance effective $\propto C_v \cdot (\text{ouverture}/100)$ ; dans la loi $K Q|Q| = \Delta\pi$, $K \propto 1/(C_v \cdot \text{ouverture})^2$ → diamètre effectif $D_{\text{eff}} \propto \sqrt{C_v \cdot \text{ouverture}}$. Ouverture 0 % : arc exclu du graphe.

**Poste de livraison :** consigne $P_{\text{consigne}}$ (régulation) distincte du minimum contractuel $P_{\min,\text{livr}}$ (vérification a posteriori, avertissement si $P_{\text{aval}} < P_{\min}$).

**Implementation status:** `solver/regulator.rs`, `effective_pipe_geometry()`, boucle externe dans `solve_steady_state_with_progress`.

---

## 4.7 Demand profiles (P9)

**Units:** normal volumetric flow (Nm³/h, Nm³/s) at standard conditions (15 °C, 1.01325 bar), consistent with the hydraulic solver and GasLib.

Thermosensitivity (French distributor linear model, as used for delivery-point forecasting):

$$
Q_{\mathrm{chauff}}(T_{\mathrm{ext}}) = \min\!\bigl(\alpha \max(0,\; T_{\mathrm{seuil}} - T_{\mathrm{ext}}),\; Q_{\mathrm{chauff,max}}\bigr)
$$

$$
Q_{\mathrm{ref}}(T_{\mathrm{ext}}) = Q_0 + Q_{\mathrm{chauff}}(T_{\mathrm{ext}})
\quad [\mathrm{Nm}^3/\mathrm{h}]
$$

$Q_{\mathrm{ref}}$ is the **mean hourly flow** at the given outdoor temperature (not the peak hour). $Q_0$ is base load (DHW, cooking, continuous process); heating is zero when $T_{\mathrm{ext}} \ge T_{\mathrm{seuil}}$ (typically 17 °C in distributor models, zones H1–H2). Preset categories target **aggregated delivery / offtake nodes** on a transmission or distribution network, not individual end customers.

**Category presets:** residential (thermosensitive, evening peaks); tertiary (lower $\alpha$, weekday occupation profile); industrial ($\alpha \approx 0$, flat profile).

Daily modulation:

$$
Q_h = Q_{\mathrm{ref}}(T_{\mathrm{ext}})\, m_h,
\qquad
m_h = \frac{w_h^+}{\bar w},
\quad
\bar w = \frac{1}{24}\sum_k w_k,
\quad
w_h^+ = \max(0, w_h),
$$

$$
s_h = \frac{w_h^+}{\sum_k w_k^+},
\qquad
m_h = 24\, s_h \quad \text{when } w_k \ge 0 \;\forall k.
$$

Then $\frac{1}{24}\sum_h Q_h = Q_{\mathrm{ref}}$ (conservation du débit horaire moyen).

$$
d_h = -\frac{Q_h}{3600} \quad [\mathrm{Nm}^3/\mathrm{s}] \text{ (withdrawal)}.
$$

Outdoor temperature $T_{\mathrm{ext}}$ does **not** modify gas temperature in pipes (isothermal network). One scalar $T_{\mathrm{ext}}$ applies to all profile nodes per step.

**Timeseries (quasi-steady):** each hour solves a full steady-state; transient pipe dynamics are ignored. Warm-start uses the previous converged pressure field when $\sum_i|d_i-d_i^{\mathrm{prev}}|/\sum_i|d_i^{\mathrm{prev}}| \le 3$; on Newton failure, a cold restart is attempted.

**Implementation:** `solver/demand.rs`, `resolve_demands`, `solver/timeseries.rs`.

### 4.7b Transient PDE storage (MVP) ✅

On a 1D pipe cell (isothermal), continuity with normal volumetric flow $Q$ (Nm³/s) is:

$$
A\,\Delta x\,\frac{\partial\rho}{\partial P}\,\frac{\partial P}{\partial t} + \rho_n\,\frac{\partial Q}{\partial x} = 0
$$

Storage capacitance used by the implicit Euler step (`storage_capacitance_nm3_per_bar`):

$$
C = \frac{A\,\Delta x}{\rho_n}\,\frac{\partial\rho}{\partial P} \quad [\mathrm{Nm}^3/\mathrm{bar}]
$$

with $\rho_n$ at 15 °C / 1.01325 bar. Aggregated linepack remains $M = \sum \rho(P_{\mathrm{moy}})\,A\,L$ [kg].

Segment conductance (quasi-steady coupling $Q \approx G\,\Delta P$, $\Delta P$ in bar):

$$
G = \frac{2 P_{\mathrm{ref}}}{R \sqrt{Q_{\mathrm{prev}}^2 + \varepsilon^2}} \quad [\mathrm{Nm}^3/(\mathrm{s}\cdot\mathrm{bar})], \quad \varepsilon = 10^{-3}\ \mathrm{Nm}^3/\mathrm{s}
$$

**Implementation:** `solver/transient/system.rs`, `solver/transient/linepack.rs`.

#### Schéma volumes finis conservatif (implicit Euler)

Toutes les cellules $i = 0 \ldots n-1$ sont des cellules de stockage. La continuité discrète par cellule :

$$
C_i \frac{P_i^{n+1} - P_i^n}{\Delta t} = Q_{i-1/2} - Q_{i+1/2},
\quad Q_{j-1/2} = G_j (P_{\mathrm{left}} - P_{\mathrm{right}})
$$

**BC amont** (pression Dirichlet sur le bord, pas une cellule) : $P_{\mathrm{left}} = P_{\mathrm{source}}$ pour $Q_{-1/2} = G_0 (P_{\mathrm{source}} - P_0)$.

**BC aval** : $Q_{n-1/2,\mathrm{out}} = -\dot V_{\mathrm{sink}}$ (débit normal imposé, positif vers l'aval si prélèvement).

Cellule $0$ ($n > 1$) : $(1 + \alpha_0 + \alpha_1) P_0 - \alpha_1 P_1 = P_0^n + \alpha_0 P_{\mathrm{source}}$, avec $\alpha_0 = \Delta t\, G_0 / C_0$, $\alpha_1 = \Delta t\, G_1 / C_0$.

Cellule unique ($n = 1$) : $(1 + \alpha_0) P_0 = P_0^n + \alpha_0 P_{\mathrm{source}} + (\Delta t / C_0)\,\dot V_{\mathrm{sink}}$.

Dernière cellule ($n > 1$) : $-\alpha_{\mathrm{left}} P_{n-2} + (1 + \alpha_{\mathrm{left}}) P_{n-1} = P^n + (\Delta t / C)\,\dot V_{\mathrm{sink}}$.

Après résolution : $Q_0 = G_0 (P_{\mathrm{source}} - P_0)$, $Q_i = G_i (P_{i-1} - P_i)$ pour $i = 1 \ldots n-1$, $Q_n = -\dot V_{\mathrm{sink}}$.

Le bilan masse $\Delta M \approx \rho_n \int (Q_{\mathrm{in}} - Q_{\mathrm{out}})\, dt$ est vérifié par `test_pde_mass_balance_integrated` (seuil relatif 5 %).

---

### 4.8 NoVa feasibility — bounded local solver (Phase VIII) ✅

The **validation of nominations** (NoVa) problem asks: given a nomination (fixed nodal flow
balances $d_i$), does there exist a setting of the active elements and a pressure/flow state
satisfying all bounds $P_i \in [P_i^{\min}, P_i^{\max}]$? This is a non-convex feasibility
problem (Pfetsch et al., ZIB-Report 12-41). GazFlow implements a **local** feasibility search,
opt-in via `GAZFLOW_NOVA_FEASIBILITY=1`.

#### Formulation

Decision / state variables:
- Squared pressures $\pi_i = P_i^2$ at every node (entries included).
- Compressor ratios $r_k \in [1, r_k^{\max}]$ (decision variables, hard coupling $P_{\text{out}}^2 = r_k^2 P_{\text{in}}^2$).
- Control-valve setpoints $s_j \in [P_{\text{out},j}^{\min}, P_{\text{out},j}^{\max}]$ (decision variables).

Constraints:
1. **Mass conservation** at every non-fixed node: $F_i(\boldsymbol{\pi}) = \sum_j Q_{ij}(\boldsymbol{\pi}) + d_i = 0$ (§4.1).
2. **Pressure bounds** (native `.net` `[pressureMin, pressureMax]` for all nodes, plus scenario contract envelopes): enforced as a **soft penalty** added to the nodal residual:
$$
F_i \mathrel{+}= w \cdot \big[\max(0, P_i^{\min} - P_i) + \max(0, P_i - P_i^{\max})\big]
$$
with Jacobian contribution $\partial F_i / \partial \pi_i = -w/(2 P_i)$ when active. Weight
$w$ = `GAZFLOW_NOVA_NATIVE_PENALTY_WEIGHT` (default = scenario penalty weight).
3. **Gauge reference**: the pressure level is pinned by the scenario slack (one fixed-pressure
node). Entries are **free** within their `.net` bounds (no transport anchor); their flow is fixed
by the nomination.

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

**Methodological honesty (per Pfetsch et al.):** a local solver can confirm feasibility
(`Feasible`) but **cannot prove infeasibility**. `BoundViolation` and `NotSolvedLocal` mean
"not solved to feasibility locally", **not** "infeasible". A definitive infeasibility verdict
requires a global solver (SCIP/Couenne/BARON).

**External verification (Phase VIII-bis, July 2026):** the same bounded NoVa NLP was rebuilt
**independently** in Pyomo directly from the GasLib `.net`/`.scn`
(`scripts/nova/nova_pyomo.py`) using the P² model of §1.2b (smooth reformulation
$P_u^2 - P_v^2 = K\,Q\sqrt{Q^2+\varepsilon^2}$, compressor $P_{\text{out}} = r\,P_{\text{in}}$
with $P_{\text{out}} \le \text{pressureOutMax}$, CV as bounded reducer, gauge fixed at the
scenario slack), and solved with **IPOPT** (COIN-OR interior-point NLP) in a Docker image
(`scripts/nova/Dockerfile`). On `nomination_mild_618`, IPOPT **exhibits a feasible point**
under the full nomination (mass violation $\le 2.6\!\times\!10^{-12}$, 0 bound violations,
all marginal sinks in contract bounds). This is a constructive proof of feasibility, so no
global solver is needed for `mild_618`. The NLP is non-convex: multithreaded IPOPT reaches
the feasible point only ~20% of runs from a naive start (others stop at non-feasible local
minima of the Phase-1 slack objective); pinning `OMP_NUM_THREADS=1` makes it reliable (5/5).
The in-repo bounded local Newton still reports `NotSolvedLocal` on `mild_618` from a cold start. The product path then asks **IPOPT on the same in-repo NLP** (`feature nlp-ipopt`, default `GAZFLOW_NOVA_IPOPT_ESCALATION=on-notsolved`) and publishes that point when found. An independent Pyomo/IPOPT model (ρ_eff=50) also exhibits a feasible point — see below. A Newton `NotSolvedLocal` without an IPOPT point is a local-solver weakness, not evidence against feasibility.

**Implementation:** `solver/newton.rs` (`PressureBoundContext::from_network_nova`),
`gaslib/scenario.rs` (`nova_feasibility_enabled`, entry-anchor bypass),
`solver/nova_diagnostics.rs` (`nova_feasibility_report`). Bench: `phase-viii-nova` tag.
External model: `scripts/nova/{nova_pyomo.py,Dockerfile}`, log
`scripts/nova/results/mild_618_ipopt_FEASIBLE.log`. Warm-start hook for the in-repo solver:
`GAZFLOW_INITIAL_PRESSURES_FILE` (JSON `{node_id: pressure_bar}`) in `compressor_diag`, threaded
through `solve_with_mass_balance_refinement`; used in the Phase VIII-ter convergence
investigation (see `docs/science/validation.md`).

---

## 5. MVP assumptions and current model status

| Feature                           | Status        | Notes |
| --------------------------------- | ------------- | ----- |
| Compressibility Z (Papay)         | ✅ implemented | Kay pseudo-criticals + Papay |
| Density $\rho(P,T)$               | ✅ implemented | Composition + Papay |
| Dynamic viscosity (Lee-Gonzalez)  | ✅ implemented | SPE-1340-PA |
| Dynamic Re in `pipe_resistance_hydraulic` | ✅ implemented | When $|Q|>0$ |
| Newton Jacobian Re                | ✅ $10^7$ plateau | Stabilité numérique ($Q=0$) |
| Uniform temperature 288 K         | ✅ implemented | Thermal profile ⬜ |
| Gravity $\rho g \Delta h$         | ✅ implemented | §1.2 |
| Multi-component gas (G20 default) | ✅ implemented | `GasComposition` |
| Compressors (MVP uplift)          | ✅ implemented | Enthalpic model ⬜ |
| Steady state                      | ✅ implemented | — |
| Transient PDE (1D isothermal)     | 🟨 MVP         | Trees+cycles FV ; algebraic equipment ; API CI nodale + `picard_relax` ; TRR154 smoke stabilité (ρ_*, CI spatiale Rust) — pas oracle trajectoire |
| Hybrid Newton + Jacobi fallback   | ✅ implemented | `newton.rs` |
| Régulateurs / détendeurs (P8)     | ✅ MVP         | Boucle externe + slack aval |
| Vannes Cv (P8)                    | 🟨 MVP         | $D_{\text{eff}} \propto \sqrt{C_v \cdot \text{ouverture}}$ |
| Profils de demande (P9)           | ✅ MVP         | §4.7 thermo + profil journalier |
| Fixed $\rho_{\text{eff}}=50$ legacy | 🟨 test only | `pipe_resistance()` baseline |

---

## 5b. Validation against reference solutions ✅ (pressions)

GasLib provides `.sol` files with reference pressures and flows for each instance. Validation is done in two tiers:

| Tier                         | Max relative error (pressure) | Conditions                                   |
| ---------------------------- | ----------------------------- | ------------------------------------------- |
| MVP (fixed ρ, Z=1)           | < 5%                          | Acceptable for nodes at ~50–80 bar pressure  |
| Post-upgrade (ρ(P,T), Papay)  | < 5% (GasLib-11 OK)           | Cible < 1 % sur jeux élargis ⬜               |

**Method:**

$$
e_i = \frac{|P_i^{\text{calc}} - P_i^{\text{ref}}|}{P_i^{\text{ref}}} \times 100
$$

The test `test_gaslib_11_vs_reference_solution` (T2-8) will load the `.sol`, run the solver with the same demands, and check $\max_i(e_i) < \text{threshold}$.

---

## 6. References

- Osiadacz, A.J. (1987). *Simulation and Analysis of Gas Networks*. Gulf Publishing.
- Ríos-Mercado, R.Z., Borraz-Sánchez, C. (2015). Optimization problems in natural gas transportation systems. *Applied Energy*, 147, 536-555.
- Schmidt, M. et al. (2017). GasLib — A Library of Gas Network Instances. *Data*, 2(4), 40.
- Swamee, P.K., Jain, A.K. (1976). Explicit equations for pipe-flow problems. *ASCE J. Hydraulic Division*, 102(5), 657-664.
- Papay, J. (1968). A termelestechnologiai parameterek valtozasa a gaztelepek muvelese soran. *OGIL Muszaki Tudomanyos Kozlemenyek*, Budapest.
- Lee, A.L., Gonzalez, M.H., Eakin, B.E. (1966). The viscosity of natural gases. *JPT*, 18(8), 997-1000.
