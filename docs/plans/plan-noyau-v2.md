# Core plan v2 - what is being built and why

This document sets GazFlow's **scientific and architectural objectives**. The detailed work packages are in [`plan-noyau-v2-lots.md`](plan-noyau-v2-lots.md). The findings behind the plan appear in [`docs/science/audit-2026-12.md`](../science/audit-2026-12.md) (identifiers `A-…`).

This plan **replaces** `implementation-plan.md`, `completion-plan.md`, `production-sprint-plan.md` and `operational-roadmap.md` for all aspects related to the computational engine. These files receive a banner "replaced by" at work package L0.

## 1. On one page

**Problem.** GazFlow 0.2.0 has a flow law only since November 2026, but the rest of the engine does not hold: false regulators and compressors, transient without waves, non-converged results presented as valid, physics driven by 87 environmental variables, no external validation (audit, §1 and §2).

**Decision.** Build a **new computational core** in a separate library and connect the existing API, UI, import pipeline and parsers to it. Keep the old solver until parity is reached, then remove it.

**Guiding idea.** A single system of equations, written once:

- the unknowns are the **pressures at nodes** and the **mass flow rates in elements**;
- each element (pipe, valve, pressure regulator, station) provides its **equations** and their derivatives;
- the **steady-state** is this system without the ∂/∂t terms; the **transient** is the same system with these terms. The initial state of a transient is thus, by construction, an exact equilibrium of the scheme;
- **Simulation** solves this system under given control inputs; **Nomination Validation (NoVa)** optimizes over the same system by releasing the control inputs.

**What is included in the detailed plan** (arbitrages of 4 December 2026): transient Euler isothermal, complete compression stations, thermal, gas quality, and energy. **Validation**: analytical solutions and open-source tools in continuous integration. **Compatibility**: assumed discontinuity, API and exports v2.

**What is not in the plan**: online state estimation, leak detection, dynamic optimization, global solver infeasibility proof, direct comparison to SIMONE (no reference cases available). See §9.

## 2. Decisions

| Id | Decision | Reason |
|---|---|---|
| D1 | New kernel in library `gazflow-core` with no web or file dependencies. | Test the physics alone; make access to environment variables impossible during computation. |
| D2 | Unknowns: pressure per node, mass flow rate per element (node-arc formulation). In steady state, a pipe carries **one** flow (mass continuity imposes this); in transient, it carries a flow per mesh point. | Linear mass balance; no square root singularity at zero flow (A-C2); each component becomes a local equation. |
| D3 | Internal state in strict SI units: absolute Pa, kg/s, K, molar fractions. Volumetric flow rate is only specified at inlets and outlets, with explicit reference conditions. | Removes ambiguity between 0 °C and 15 °C (A-M10) and the original error in normal flow rate. |
| D4 | Steady state and transient simulations share the residual assembly. | Initial state at equilibrium (A-C6); same components in both regimes (A-M21). |
| D5 | Exact derivatives via automatic differentiation on element equations: dual numbers for the Jacobian, dual vectors of order 2 for the Hessian of the NLP (one pass on the element's Lagrangian). Each element has only a few local variables, so the cost is therefore low. | The Jacobian is always consistent with the residual (A-M13); exact Hessian for IPOPT (much more robust than a quasi-Newton approximation). |
| D6 | GERG-2008 as default equation of state over the entire range. A simple pseudo-critical EOS remains available for comparison with tools that use it. PR-78 and the Papay↔PR-78 mixing band are removed. | A-C8, A-M9; a single reference, already linked. |
| D7 | Components with states (regulator, station, valve) are written as **complementarity conditions**: one smooth non-differentiable equation per component, containing all its modes. Solved by **semi-smooth Newton** (the mode is re-evaluated at each Newton iteration, not in an external loop). The same formulation is used in the NLP (constraint complementarity program). | A-C1, A-M4, A-M13; no switching heuristic or hysteresis; local superlinear convergence has been proven for this class of methods. |
| D13 | Elements with no loss (`p₁ = p₂`) are **contracted** before solving: their nodes merge. A structural analysis precedes all computations and identifies the causes of an ill-posed problem. | A loop of lossless elements makes the system singular (indeterminate circulation); smaller system; readable diagnostics. |
| D14 | Performance is a tested requirement: budgeted cost (§5.3), continuous integration benchmarks, regression exceeding 20% blocking. | Explicit request; avoids discovering the cost of GERG or meshing at project end. |
| D8 | Every model or solver option is a field in a `ModelOptions`/`SolverOptions` structure, passed in the request and copied into the result. No environment variables are used in the computation. | A-M31; reproducibility. |
| D9 | Every result carries a `status`. A non-converged state is never returned as a usable result; no consumer can ignore it (distinct Rust-type). | A-C3. |
| D10 | A simulation requires a declared pressure condition. Without it: error "underdetermined problem". No automatic anchoring. Pressure level is free only in NoVa mode. | A-M12. |
| D11 | No output generated by GazFlow serves as an oracle. Non-regression values are accepted only after external reconciliation and carry the model's fingerprint. | Audit, method. |
| D12 | Compatibility break: API `/api/v2`, exports `gazflow-export/v2`. Results v1 are marked as non-comparable. | Trade-off. |

## 3. Conventions

### 3.1 Internal quantities and units

| Quantity | Symbol | Internal unit | Remark |
|---|---|---|---|
| Pressure | p | Absolute Pa | bar and barg only at inlet-outlet boundaries |
| Mass flow rate | ṁ | kg/s | positive from `from` to `to` within the element |
| Temperature | T | K | |
| Composition | x | molar fractions, Σ = 1 | 21 components GERG-2008 |
| Length, diameter, roughness, altitude | L, D, k, h | m | |
| Node injection | s | kg/s | positive if gas enters the network |

### 3.2 Normal volumetric flow rate

The normal flow rate exists only at inlet and outlet: `Q_n = ṁ / ρ_n`, with `ρ_n` being the volumetric density under reference conditions. A structure `ReferenceConditions { temperature_k, pressure_pa }` accompanies any value expressed in normal volume or energy per unit volume. Two cases:

- **GasLib**: the conversion uses `normDensity` from the file (`ṁ = Q_n · normDensity`). It thus does not depend on the reference temperature (see A-H2, to be documented in work package L3).
- **Other sources**: `ρ_n` comes from the EOS under the conditions declared by the source; default value is 0 °C, 101 325 Pa ("normal"), stated in the response.

The term "Nm³" is reserved for 0 °C. At 15 °C, it is written as "Sm³".

### 3.3 Calorific value

PCS and Wobbe index according to ISO 6976, with combustion and counting temperatures **declared**. The default value is set in work package L2 based on the transporter's regulations, cited as source; it is not stored in memory. Energy equals `E = Q_n · PCS` only if both use the same volume reference; the Rust type imposes this.

## 4. Target physical model

Each equation below must be present in `docs/science/model/` with the same notation (see §7). When a detailed formula depends on a source (map coefficients from GasLib, standard), the agent **copies the formula from the cited source** and records the reference; it does not reconstruct it from memory.

### 4.1 Gas

- Volumetric density `ρ = p / (Z·R_s·T)`, `R_s = R/M(x)`.
- EOS interface: `Z`, `ρ`, `∂ρ/∂p|_T`, `∂ρ/∂T|_p`, `c_p`, `c_v`, `κ`, Joule-Thomson coefficient `μ_JT`, speed of sound, specific enthalpy `h(p, T, x)`.
- Implementations: `Gerg2008` (default); `PseudoCritical` (Papay or linear AGA form `Z = 1 + 0,257·p_r − 0,533·p_r/T_r`, derived from `p_c`, `T_c`, `M` provided by the data set), to reproduce GasLib literature models; `IdealGas` for testing and some benchmarks.
- Dynamic viscosity: Lee-Gonzalez-Eakin for natural gas; method valid for hydrogen-rich mixtures above a documented threshold (choice and validation against CoolProp in work package L2).
- Calorific value: ISO 6976 for 21 components.

### 4.2 Pipe, steady state

Mass balance, kinetic term neglected (option to include):

```
dp/dx = − λ·ṁ·|ṁ| / (2·D·A²·ρ) − ρ·g·sin α
```

On a segment with `Z_m`, `T_m` constant, and elevation difference `Δh = h₂ − h₁`:

```
p₁² − e^s · p₂² = λ·L_e·Z_m·R_s·T_m / (D·A²) · ṁ·|ṁ|
s   = 2·g·Δh / (Z_m·R_s·T_m)
L_e = L·(e^s − 1)/s          (L_e = L si Δh = 0)
p_m = ⅔·(p₁ + p₂ − p₁·p₂/(p₁ + p₂))        (forme sans 0/0 quand p₁ = p₂)
Z_m = Z(p_m, T_m, x)
```

This equation is written **per cell**; a single-cell pipe is its special case. It is the same cell equation used in transient simulations (§4.3): there is only one flow law in the core.

Friction coefficient `λ(Re, k/D)` with `Re = 4·|ṁ| / (π·D·μ)` **real**:

- Laminar `λ = 64/Re`;
- Turbulent flow. Choose Colebrook-White or Hofer (explicit) in `ModelOptions`. Nikuradse (fully rough) is available for comparison. Solve Colebrook-White to machine precision in a **fixed** number of iterations (Clamond’s algorithm, 2009, or equivalent) to allow automatic differentiation without a stopping test.
- C¹ continuity between Re = 2000 and 4000;
- Pipe efficiency `η`: `λ_eff = λ/η²`.

Useful consequence: in laminar flow, `λ·ṁ·|ṁ|` is **linear in ṁ**. The flow equation is thus regular at zero flow without requiring artificial regularization terms.

Mandatory implementation: the friction routine does not return `λ` (infinite at zero flow) but returns `g(ṁ) = λ·|ṁ|`, which equals `16·π·D·μ` in laminar flow; the laminar-turbulent transition occurs at `g`, with a regularity **C²** (required for the exact Hessian of the NLP). The friction term is written everywhere as `g(ṁ)·ṁ`.

### 4.3 Pipe, transient regime (isothermal Euler)

```
∂ρ/∂t + (1/A)·∂ṁ/∂x = 0
(1/A)·∂ṁ/∂t + ∂p/∂x + (1/A²)·∂(ṁ²/ρ)/∂x = − λ·ṁ·|ṁ| / (2·D·A²·ρ) − ρ·g·sin α
```

The convective term `∂(ṁ²/ρ)/∂x` is optional and disabled by default (negligible when gas velocity is much smaller than sound speed). Inertia `∂ṁ/∂t` is **always** present: this is what is currently missing (A-C4).

**Discretization.** Box-implicit scheme (Kolb, Lang, Bales, 2010): unknowns `(p_i, ṁ_i)` at the mesh points of each pipe, equations written at the center of each cell.

```
continuité :  [ρ_i + ρ_{i+1}]^{n+1} − [ρ_i + ρ_{i+1}]^n      ṁ_{i+1}^{n+1} − ṁ_i^{n+1}
              ─────────────────────────────────────────── + ───────────────────────── = 0
                               2·Δt                                  A·Δx
```

Momentum is written in **p² form with exponential adjustment**: the equation is multiplied by p, and gravity is integrated exactly over the cell rather than being averaged. The steady-state limit then reproduces exactly the formula of §4.2, including slope, regardless of `Δx`, and cells compose exactly.

```
s_c  = 2·g·(h_{i+1} − h_i) / (Z_c·R_s·T_c)          Z_c = Z(p_m de la maille, T_c, x)
Δx_e = Δx·(e^{s_c} − 1)/s_c                          (développement en série si |s_c| < 1e-6)

p̄·[ṁ_i + ṁ_{i+1}]^{n+1} − p̄·[ṁ_i + ṁ_{i+1}]^n     e^{s_c}·(p_{i+1}²)^{n+1} − (p_i²)^{n+1}
────────────────────────────────────────────── + ───────────────────────────────────────── = − ½·[Φf_i + Φf_{i+1}]^{n+1}
                   2·A·Δt                                         2·Δx_e

Φf = Z_c·R_s·T_c · g(ṁ)·ṁ / (2·D·A²)                 p̄ = ½·(p_i + p_{i+1})^{n+1}
```

Verification: without time term and with uniform flow, `p_i² − e^{s_c}·p_{i+1}² = Z_c·R_s·T_c·g(ṁ)·ṁ·Δx_e/(D·A²)`, i.e., the equation of §4.2.

A form in which gravity is averaged at both ends of the cell would yield only a Padé approximation of `e^s` (error of order s³/12): it is **excluded**, as it would cause divergence of the steady state and the transient limit on sloped pipes.

The convective term, when activated, receives its own discretization, specified and tested in lot L6 (excluded by default).

This choice of form is verified by the tests in lot L6 (convergence order, steady-state accuracy with and without slope).

**Required properties.**

- Mass conservation: with `M = Σ A·Δx·(ρ_i + ρ_{i+1})/2`, the scheme verifies an exact discrete identity. For implicit Euler: `M^{n+1} − M^n = Δt·(ṁ_entrant − ṁ_sortant)^{n+1}`. For an integrator of order 2, the identity is that of the scheme (to be written in the documentation and tested as is). It stems from the continuity equation tolerance, which has **its own tolerance**, tighter than the rest (1e-12 relative by default). `ρⁿ` is stored, never recomputed with another state model.
- Monotonicity: the box scheme with implicit Euler oscillates cell by cell if the time step is too **small** compared to `Δx/c` (a CFL-type inverse condition of order `Δt ≥ Δx/(2·(c − |v|))`; exact bound to be copied from Kolb, Lang, Bales). The time-step controller respects this lower bound, the mesh of long pipes is chosen accordingly, and very short pipes are treated as a single algebraic cell.
- Steady-state limit: by removing terms involving `1/Δt`, the steady-state system is obtained. The steady-state solver **is** this assembly without temporal terms.
- Time integration: implicit Euler first; then order 2 (BDF2 with variable step or TR-BDF2) with **step control by local error estimation** on p and ṁ.

**Nodes.** Pressure is continuous across all ends of elements connected to a node; balance `Σ ṁ_entrants − Σ ṁ_sortants + s = V_nœud·dρ/dt` (`V_nœud = 0` by default).

### 4.4 Components

Each component connects two nodes, carries a flow rate `ṁ`, and provides one equation per mode.

| Component | Modes and equations |
|---|---|
| ShortPipe | `p₁ = p₂` |
| Valve | open: `p₁ = p₂`; closed: `ṁ = 0` |
| Check valve | passing: `p₁ = p₂`, requires `ṁ ≥ 0`; blocked: `ṁ = 0`, requires `p₁ ≤ p₂` |
| Resistance | `p₁ − p₂ = ζ·ṁ·|ṁ| / (2·ρ_amont·A²)` (or fixed loss for the GasLib linear type) |
| Regulator / control valve GasLib | **In service** (automatic): regulates `p₂ = p_consigne`; fully open `p₂ = p₁ − Δp_ouvert(ṁ)` if upstream does not suffice; closes (`ṁ = 0`) if downstream is higher. **Forced bypass** (control): `p₁ = p₂`, flow in both directions. **Forced closed** (control): `ṁ = 0`. Setpoint flow: see projected shape. |
| Cv valve | IEC 60534, compressible flow with expansion factor `Y` and critical flow |
| Compression station | **Stop** (control): `ṁ = 0`. **Bypass** (control): `p₁ = p₂`, `ṁ ≥ 0`. **In service**: setpoint and limits (§4.5); if setpoint is below suction and a bypass exists, the station operates in bypass mode. |

**Control or calculation?** The *forced* states (valve open or closed, forced bypass, shutdown) are **inputs** to the simulation: scenario, event, decision `.cdf`. What the core computes is the automatic behavior of an organ in operation. In NoVa mode, forced states are set by scenario or enumerated (§4.8).

**Writing by complementarity (D7).** The table above describes the modes; the code does not write an equation per mode but **a non-smooth equation per organ**, whose modes are the branches. Notation: `a ⟂ b` means `a ≥ 0`, `b ≥ 0`, `a·b = 0`.

- Check valve: `0 ≤ ṁ ⟂ (p₂ − p₁) ≥ 0`. Open if `ṁ > 0` (then `p₂ = p₁`), blocked if `p₂ > p₁`.
- Regulator in service with `p_cible = min(p₁ − Δp_ouvert(ṁ), p_consigne)`: `0 ≤ ṁ ⟂ (p₂ − p_cible) ≥ 0`. We recover: regulation (`ṁ > 0`, `p₂ = p_consigne`), wide open (`ṁ > 0`, `p₂ = p₁ − Δp_ouvert`), closed (`ṁ = 0`, `p₂ ≥ p_cible`). **`Δp_ouvert(ṁ)` must vanish at zero flow** (quadratic law in ṁ): with constant losses, there would exist a range of `p₂` where the organ would remain closed incorrectly. Constant losses from GasLib files are converted according to a rule written in ADR at work package L5a.
- Maximum flow `ṁ_max`, or setpoint flow (`ṁ_max = ṁ_consigne`): projected form `ṁ − Proj_[0, ṁ_max]( ṁ − c·(p₂ − p_cible) ) = 0`; `c > 0` is a scaling factor.
- General form with multiple limits (stations, §4.5). Each limit is written as a **margin** `r_k ≥ 0` : `r_0 = p_consigne − p₂`, `r_1 = p₁ − p₁,min`, `r_2 = n_max − n`, `r_3 = P_max − P`, etc. The active component checks `min(r_0, r_1, …, r_k) = 0` (the most constraining margin is zero, the others are positive); with the possibility of closing: `0 ≤ ṁ ⟂ min(r_0, …, r_k) ≤ 0` in the sense "flow rate is zero, or the margin is minimal zero". Lot L5 writes the exact equation and its truth table, and verifies that the sign of each margin is consistent with the direction in which the machine acts on the variable (increasing speed increases `p₂`, decreases `p₁`).

Uniqueness. Two identical components in parallel, or two regulators with the same setpoint, result in a singular system (the flow distribution is indeterminate). Workarounds, all declared and visible in the result: static behavior of regulators (`p₂ = p_consigne − ε·ṁ`, ε given as an option, small); minimal linear resistance of a passing component; one component whose both ends fall into the same contracted group has zero flow and is flagged.

Each condition becomes an equation of the system. Solution:

- Near the solution, function `min` (or projection) and **semi-smooth Newton**: the active branch is re-evaluated at each iteration and its derivative is automatically computed. This is equivalent to a primal-dual active set strategy; there is no external loop, nor hysteresis;
- Far from the solution, the **Fischer-Burme-merister** function `φ(a, b) = a + b − √(a² + b²)` replaces `min`: `½‖F‖²` is then differentiable and the linear search has a guaranteed descent direction. The transition from one to the other occurs on a residual criterion, written in `SolverOptions`;
- Deterministic rule when `a = b`; new attempt on the other branch if the Jacobian is singular; refactorization whenever the active set changes; cycle detection, followed by pseudo-transient continuation (§5.1).

Each component exposes **two forms** of the same law, side by side within the same module and tested against each other: the equation form (simulation) and the constraint form (pairs `(a, b)` and inequalities, for the NLP, §4.8).

For each component, lot L5 writes the **truth table** (regions of the space `(p₁, p₂, ṁ)` → mode) and tests each region and each boundary. The mode of each component is an **output** of the calculation, re-evaluated on the solution.

In transient mode, components remain algebraic: the same equation is solved at each time step.

Isenthalpic expansion in all laminating components: `h(p₂, T₂, x) = h(p₁, T₁, x)` (active when thermal effects are enabled).

### 4.5 Compressor station

Parameters per machine:

```
H_ad  = κ/(κ−1) · Z₁·R_s·T₁ · [ (p₂/p₁)^((κ−1)/κ) − 1 ]        hauteur isentropique [J/kg], κ = exposant isentropique
P     = ṁ·H_ad / η_ad                                           puissance à l'arbre [W]
Q₁    = ṁ / ρ(p₁, T₁)                                           débit volumique à l'aspiration
T₂    = T₁ · [ 1 + ( (p₂/p₁)^((κ−1)/κ) − 1 ) / η_ad ]           température de refoulement
```

`κ` is the real gas isentropic exponent at suction, not `c_p/c_v`. With GERG-2008, an exact variant is available as an option: `H = h(p₂, s₁) − h₁`, followed by `T₂` via `h(p₂, T₂) = h₁ + H/η_ad`. Since GasLib maps are defined using the above formula, this version is used by default with these data.

- **Turbocompressor**: the speed `n` is an **unknown** per machine, governed by equation `H_carte(Q₁, n) = H_ad(p₁, p₂)`. `H_ad(Q₁, n)` and `η_ad(Q₁, n)` are quadratic, pump and throttling lines, speed range `[n_min, n_max]` (GasLib files `.cs`).
- **Piston compressor**: mass flow rate `Q₁ = V_op·n`, limits on flow rate and torque (GasLib format formulas, to be copied from source).
- **Drive**: maximum power as a function of speed and ambient temperature; specific consumption as a function of power; **fuel gas** drawn at suction when drive is a gas turbine: the element's unknown is the inlet flow rate `ṁ_e`, and outlet flow rate equals `ṁ_s = ṁ_e − ṁ_carburant(P)`. Each node balance uses its own value.
- **Configuration**: stages in series of parallel units; flow rate is equally distributed among identical units; configuration is given (request or `.cdf`) or selected by enumeration (feasible, minimum power).
- **Station**: inlet and outlet pressure losses, cooler (`T₂` capped at the air refrigerant setpoint), internal bypass.

**Control**: a setpoint (discharge pressure, suction pressure, flow rate, rate or speed) and a list of **limits**. All limits are written as positive margins, and the most constraining one is set to zero (general form of §4.4):

- high limits, which override the setpoint when reached: maximum discharge pressure, minimum suction pressure, maximum speed, maximum power, throttling;
- lower limits that the machine cannot satisfy alone: pumping and minimum speed. Two possible treatments, selectable in the station data: **recycling** (a recycling flow becomes an unknown, the machine remains on its pumping line), or explicit status **"out-of-envelope"** with the involved limit. No silent points below the pumping line;
- setpoint below suction: bypass if the station has one (`p_cible = max(p₁ − Δp_bp, …)`), otherwise compression shutdown is signaled. A station never laminates with negative height;

The result indicates which equation is active and the margins at the other limits. **No out-of-envelope operating point is returned without explicit indication;**

### 4.6 Thermal

Pipe, steady state, per cell:

```
ṁ·c_p·dT/dx = − π·D·U·(T − T_sol) + ṁ·c_p·μ_JT·dp/dx − ṁ·g·sin α
```

Form without division by `ṁ` (valid in both flow directions); at zero flow it yields `T = T_sol`.

`U`: global heat transfer coefficient (GasLib `heatTransferCoefficient` input, or declared value). Node: mixture enthalpy, `Σ_entrants ṁ·h + ṁ_injecté·h_injecté = (Σ_sortants ṁ)·h(T_nœud)`, with a common enthalpy reference **across all compositions**. Components: §4.4 and §4.5.

At fixed flow rates, temperatures at nodes and along pipes form an upwind linear system with the stencil determined by flow direction. Iterate hydraulics ↔ thermal calculations to a fixed point using criteria on both T and p. A link with near-zero flow can reverse between iterations. The coupling is damped, contributions are weighted continuously by flow, and failure to converge to the fixed point has an explicit status. In transient calculations, temperature travels with the gas and relaxes toward the soil temperature (work package L7b).

### 4.7 Gas quality and energy

- Each input has a composition. Steady state: at fixed flows, node composition is the solution of an upstream linear system in molar flows (same structure as thermal), iterated with hydraulic, since `ρ` and `Z` depend on `x`.
- Transient: **traced in parcels** within each pipe (gas slices with mass and composition), without numerical diffusion; perfect mixing at nodes. Parcels are identified by **mass coordinate** and fed by the end-flows from the box scheme (`ṁ·Δt`): the total mass of parcels in a pipe equals its linepack, exactly. The composition used in the equation of state is that of the previous time step (one-step delay, documented).
- Derived quantities per node and per delivery: PCS, Wobbe, relative density, hydrogen fraction.
- Energy-based nominations: an output may be specified in kWh/h; the mass flow rate is derived from the local PCS within the fixed-point loop.

### 4.8 Validation of nomination (NoVa)

Nonlinear optimization problem on **the same system** as the simulation:

- variables: pressures, flows, and **controls** (station and regulator setpoints);
- equality constraints: node and element equations;
- bounds: contractual and technical pressure limits, machine envelopes;
- phase 1: minimize the sum of deviations from bounds; phase 2 (if phase 1 is zero): minimize compression power or fuel gas consumption;
- components: when controls are free, the setpoint disappears from the problem; the component is described by its **operating domain** (regulator in service: `ṁ ≥ 0`, `0 ≤ p₁ − p₂ ≤ Δp_max`; station: machine envelope). Setpoints are derived from the solution. Complementarity remains only where it is physical (valves), treated by regularized relaxation (`a·b ≤ τ`, τ decreasing until a final value set relative to the acceptance tolerance);
- exact Hessian (D5);
- truly discrete states (valve open or closed, station configuration): fixed by the provided decisions (`.cdf`, request), or explored by bounded enumeration; no integer programming in this framework.

**Decision direction.**

- `Feasible`: a point has been found **and** confirmed in two stages, independently of the optimizer: (1) a **simulation** is restarted with the commands derived from the point (setpoints, states), starting from that point; (2) all bounds and envelopes are checked against the result of this simulation. The simulation requires a pressure condition (D10): it is set on a boundary designated in the report, and the computed flow rate must recover the nominal flow rate within a declared tolerance. The point is attached to the verdict.
- `NotFound`: no point was found. This is **not** proof of infeasibility.
- `Infeasible`: only when demonstrated by a simple argument (impossible mass balance, outlet not connected to an inlet).

## 5. Numerical

### 5.1 System and solution

- **Structural preparation (D13).**
  1. Contraction: elements in `p₁ = p₂` (short pipes, open valves) merge their nodes (union-find). Their flow rates are reconstructed afterwards by mass balance on a spanning tree of each group; if a loop of elements without pressure loss remains, circulation is undetermined: it is fixed to zero and **reported**. Contraction is reapplied whenever a valve changes state.
  2. Components: a component without a pressure constraint is `IllPosed` in steady state (pressure undetermined); in transient it is legitimate (gas trapped, mass conserved). This check is also **dynamic**: a regulator, a valve, or a station that closes during solution may isolate a zone with no demand. At each iteration, the components of passing elements are recalculated; the pressure of a floating zone is fixed at its current value and the zone is **reported** in the result.
  3. Structural rank: maximum coupling on the equations-unknowns graph; in case of defect, the Dulmage-Mendelsohn decomposition identifies redundant equations and free unknowns (for example, two components imposing the same pressure). The message names the objects.
- **Unknowns.** `[p aux nœuds contractés ; ṁ par élément ; points intérieurs des conduites ; commandes éventuelles]`. In steady state, **one cell per pipe by default** (the form p² is exact at `Z`, `T` constants; refinement is an option, tested). The fine mesh serves only for transient and thermal calculations.
- **Scaling.** Reference pressure and flow rate per network; rows and columns are balanced.
- **Linear algebra.** LU factorization with pivoting (`faer`), behind a separator to allow library switching. Symbolic analysis is performed once per topology and reused (Newton iterations, time steps, N-1 neighbor cases). The internal blocks of pipes are tridiagonal by 2×2 blocks: the ordering (COLAMD or equivalent) must yield nearly linear fill-in; a benchmark verifies this.
- **Semi-smooth Newton.** Exact Jacobian (D5); treatment of components described in §4.4 (Fischer-Burmeister far from solution, `min` near solution). Linear search on `½‖F‖²` scaled appropriately. The step is limited to ensure pressures remain above a positive lower bound; property tables have C¹ extensions beyond their nominal range.
- **Globalization.** On failure, use **pseudo-transient continuation with nodal capacity**. Add a fictitious storage term to each node and advance with increasing steps until steady state. This procedure is independent of the physical transient, costs less and regularizes floating zones. It remains in place after work package L6. It replaces load continuation, compressor ratio ramps and presets based on network size.
- **Initialization.** Solution of a linearized network (laminar law in p²), followed by Newton iteration. Warm start is systematically applied when a neighboring state exists (series, N-1, capacity).
- **Convergence.** Relative criteria: mass balance per node relative to the flow rate crossing the node (documented lower bound), element equations normalized by their scale, step norm. Default tolerance 1e-8 relative.
- **Status.** `Converged`, `NotConverged { raison, itérations, pire équation }`, `IllPosed { objets, raison }`.
- **Determinism.** Same inputs and options ⇒ identical result bit-by-bit on a given machine. Parallel assembly writes each element contribution into a pre-allocated location; no sum depends on the order of connections.
- **Derivative verification.** For each element, a test compares the automatic Jacobian to finite differences evaluated at randomly selected points, including near junctions.

### 5.2 Time integration

- The transient system is **algebraic-differential** (components and nodes without volume yield algebraic equations). The integrator must therefore be L-stable and "stiffly accurate": Euler implicit (order 1), followed by BDF2 with variable step or TR-BDF2 (order 2).
- Modified Newton: factorization is preserved from one iteration to the next; refactorization occurs only if convergence slows down, if the step size changes beyond a fixed ratio, or if the topology changes. This is the main performance lever in transient simulations.
- After a discontinuity (event, jump in boundary conditions, change in active set): an implicit Euler step without error control, followed by restart at order 1 and recovery. The step size does not go below the monotonicity plane of the scheme (§4.3).
- The system index depends on the topology (a component imposing a flow between two pipes may raise it to 2). Thus, error estimation applies only to differential components (density and average flow rates per cell). The ratio of successive steps is bounded by 2 for BDF2.
- Condensation: internal variables of a pipe can be eliminated in a block of two-port elements (Schur complement per pipe, in parallel). To be activated if benchmarks justify it.
- Future option, not default: linearly implicit methods (Rosenbrock), one factorization per time step.

### 5.3 Performance budget (D14)

Targets on a desktop machine with 8 cores, to be confirmed by the first measurement of the relevant work package. An error exceeding a factor of 3 triggers an analysis before proceeding.

| Computation | Target |
|---|---|
| Steady-state isothermal, GasLib-135 (cold start) | < 10 ms |
| Steady-state isothermal, GasLib-582 | < 50 ms |
| Steady-state isothermal, GasLib-4197 | < 300 ms |
| Steady-state with thermal and quality effects, GasLib-582 | < 500 ms |
| Transient 24 h, GasLib-135, controlled step size | < 2 s |
| Transient 24 h, GasLib-582, controlled step size | < 10 s |
| Transient 24 h, GasLib-4197, controlled step size | < 2 min |
| Full N-1 simulation, GasLib-582 (warm start) | < 20 s |
| NoVa, GasLib-135 | < 5 s |
| Gas state evaluation (Z and derivatives) via lookup table | < 0.2 µs; direct GERG measurement to be performed |

Order of magnitude that underpin these targets: after contraction, GasLib-582 in steady state involves about 10³ unknowns, GasLib-4197 about 10⁴; a transient on GasLib-582 meshed at 1–2 km involves about 10⁴ unknowns. These systems factorize in well less than one second.

Levers, in order: hot start; reuse of factorization (numerical refactorization with fixed pivots if the library allows, to be verified for `faer`); contraction; one cell per pipe in steady state; **gas properties** (see below); pipe condensation; deterministic parallel assembly.

**Gas properties.** GERG-2008 is costly (iterative resolution of volumetric density). Regimes selected automatically and announced in the stamp:

1. Single gas, isothermal calculation using a **one-dimensional** table in p;
2. single gas, active thermal: bicubic table in (p, T);
3. multiple sources: table on the **simplex of mixture sources** (the composition at any point is a combination of the inlet compositions; with k sources, the table has k − 1 dimensions additional), as long as k remains small; beyond that, direct parallel evaluation.

Rules to ensure Newton remains exact: the **residual** always uses the value of the model retained, continuous (no re-linearization during solution); only derivatives may be delayed. Derivatives returned by a table are **those of the interpolant**, not derivatives tabulated separately. Table error is bounded and tested (< 1e-6 relative on Z).

The EOS remains in `f64`: it returns values **and partial derivatives**, and an adaptation function injects them into dual numbers. Automatic differentiation is not performed through GERG.

## 6. Architecture

### 6.1 Partitioning

`back/` becomes a Cargo workspace:

```
back/
  Cargo.toml                      (workspace)
  crates/
    gazflow-core/                 bibliothèque de calcul : ni axum, ni tokio, ni fichiers, ni env
      src/
        units.rs                  types de grandeurs, ReferenceConditions
        gas/                      composition, eos/{gerg2008,pseudo_critical,ideal}, transport, calorific
        network/                  modèle typé : Node, Element (enum), contrôles, validation structurelle
        elements/                 une équation par organe et par mode : pipe, valve, resistor,
                                  regulator, check_valve, cv_valve, station/
        assembly/                 structure (contraction, rang), inconnues, résidu, jacobienne (AD), échelle
        linalg.rs                 trait SparseSolver, implémentation faer
        steady/                   Newton semi-lisse, mondialisation, initialisation
        transient/                maillage, schéma boîte, intégrateurs, contrôle du pas, événements
        thermal/                  profils, mélange, couplage
        quality/                  mélange stationnaire, suivi par lots
        nova/                     formulation NLP, vérificateur de point, verdict
        studies/                  N-1, capacité, séries temporelles, calibration
        options.rs                ModelOptions, SolverOptions
        result.rs                 Solution, SolveStatus, ModelStamp
    gazflow-io/                   GasLib (.net .scn .cs .cdf), GeoJSON, CSV, Shapefile, exports v2
    gazflow-server/               axum, WebSocket, stockage, API v2
    gazflow-legacy/               ancien solveur, déplacé tel quel, supprimé au lot L12
  oracles/                        conteneurs et scripts de comparaison (pandapipes, CoolProp, …)
```

### 6.2 Rules

1. `gazflow-core` neither reads files nor environment variables. A compilation test or a lint enforces this (`std::env` and `std::fs` are forbidden in the library).
2. The input network to the core is **typed and validated**: an organ is a variant of `enum` with its own fields, not a "pipe" with a `kind` field. A missing value is an import error, never a silent default value.
3. The element equations are generic with respect to the scalar type (`f64` or dual number). A single formulation is used for both the residual and the Jacobian. Each component with complementarity exposes, in addition, its constraint form for the NLP (§4.4), tested against the equation form.
4. The kernel returns `Result<Solution, SolveError>`; `Solution` exists only upon convergence. Failure diagnostics are stored in `SolveError`.
5. Every response carries a `ModelStamp`: version, complete options, network and boundary condition fingerprint, EOS, friction law, reference conditions.
6. No data set identifier, no node count-based threshold within the kernel.

### 6.3 Flow

```
fichiers ──► gazflow-io ──► Network typé ──┐
requête API v2 (options, conditions) ──────┼──► gazflow-core ──► Solution + ModelStamp ──► API v2 / exports v2 ──► UI
                                           │        ▲
                                           └── studies (N-1, capacité, NoVa) réutilisent le même assemblage
```

## 7. Target documentation

Documentation is a deliverable of each work package, not a final step. Rule: **a work package is considered complete only if its documentation section is written and reviewed against the code**.

### 7.1 Hierarchy

```
docs/
  science/
    README.md                 index : quel document répond à quelle question
    audit-2026-12.md          constats (figé ; on y ajoute seulement le statut « corrigé par Lx »)
    model/
      00-conventions.md       unités, signes, conditions de référence, notation
      01-gas.md               EOS, viscosité, pouvoir calorifique
      02-pipe.md              conduite stationnaire et transitoire, frottement
      03-elements.md          organes, conditions de complémentarité, tables de vérité
      04-stations.md          compression : cartes, puissance, commande, limites
      05-thermal.md
      06-quality-energy.md
      07-numerics.md          système, Newton, schéma boîte, contrôle du pas, critères
      08-nova.md              formulation, sens du verdict
    validation/
      README.md               matrice de validation : cas, oracle, seuil, statut, date
      cases/                  une fiche par cas : énoncé, solution de référence, source
    limitations.md            réécrit : uniquement les limites du noyau v2
  architecture/
    overview.md               réécrit : crates, flux, règles du §6.2
    adr/                      une décision par fichier (D1 à D12, puis les suivantes)
    api-v2.md                 contrat de l'API ; OpenAPI dans docs/contracts/
    export-contract.md        v2
  plans/
    plan-noyau-v2.md, plan-noyau-v2-lots.md
```

### 7.2 Writing rules

- Each `model/` document follows the same structure: **what the model represents**, equations with units, assumptions, validity domain, **what it does not represent**, where it is in the code (module path), which validation case it covers, bibliographic references.
- A documentation statement about the code's behavior cites a test that verifies it. The words « validated », « proven », « conservative » require a validation case in the green matrix.
- The documentation describes the current state. The history of phases is recorded in the git log, not in scientific documents. Current `equations.md` and `validation.md` are archived in `docs/archive/v1/` with a banner, then replaced.
- `README.md` (root of the repository): the section « what GazFlow does » is rewritten at the end of each major work package to state only what is validated.
- `AGENTS.md`: The list of truth sources is updated at batch L1.

## 8. Validation strategy

Four levels, all in continuous integration. Provisional thresholds, to be fixed at work package LV.

| Level | Content | Oracle | Threshold |
|---|---|---|---|
| V1 Analytical | Horizontal, inclined, series, parallel, loop, branch with zero flow, laminar flow | Closed-form formula | 1e-8 relative |
| V2 Properties | Z, ρ, c_p, μ_JT, speed of sound, viscosity, PCS on a mesh (p, T, x) | Reference first: NIST implementation of AGA8/GERG-2008 and ISO 20765-2; ISO 6976. CoolProp only in cross-validation | 1e-6 relative against NIST reference; tolerance by correlation (viscosity) |
| V3 Numerical verification | Manufactured solutions, convergence order in Δx and Δt, mass conservation, steady-state limit, time of arrival of a wave (L/c), oscillation period without friction (4L/c for one closed end and the other at imposed pressure; 2L/c closed at both ends; with integrator of order 2), water hammer (Δp = ρ·c·Δv); monotonicity floor of the scheme | Theory | Observed order ≥ 1.8 for a scheme of order 2; mass at 1e-10 relative |
| V4 Inter-code comparisons | Steady state: pandapipes on GasLib-11, 24, 40, 135 and synthetic networks; feasibility: GasModels.jl on GasLib-40, 135, 582. Transient: published benchmarks (triangular network of Osiadacz; long pipe from literature; TRR154 data from corpus; `morgen` under Octave) | Third-party tool with **identical closure laws** (EOS, friction) | 0.1% deviation on p and ṁ when laws are identical; deviation explained otherwise |

Rules:

- **What each third-party tool is capable of must be verified in its documentation before use**; this plan does not guarantee it. Points to check in the LV package: friction laws and compressibility model of pandapipes, and their default tolerances; pipe and compressor model of GasModels.jl (simplified laws: feasibility agreement is only valid in one direction); existence and adequacy of neighboring simulators (GasSteadySim.jl, GasTransientSim.jl); CoolProp does not apply GERG-2008 exactly to mixtures and does not always provide mixture viscosities; primary source of the triangular network (often cited via Ke and Ti, 2000); `morgen` is a model reduction platform, usable only in cross-validation.
- Before comparison, EOS, friction law, reference conditions, and boundary conditions are aligned, and this is documented in the case file. A residual discrepancy must have an identified cause or the case is marked as red.
- The oracles run within dedicated containers (`back/oracles/`), generate versioned reference files with the tool's fingerprint, and are only restarted upon request; continuous integration compares GazFlow to these files.
- Property tests (random generation of small networks): mass conservation, invariance under reversal of arc orientation, invariance under node renumbering, symmetry.
- `docs/science/validation/README.md` is generated or verified by a script based on test results, ensuring it cannot diverge from the code.

### 8.1 Where to place the tests

Principle: **each test is placed at the lowest stage capable of catching the targeted defect**, and each stage has an oracle independent of the tested code. A physical law defect must cause a single element test to fail within milliseconds, not a network-level test at the end of the chain.

| Stage | What is tested | Oracle | Where | Duration |
|---|---|---|---|---|
| T0 Gas properties | Z, ρ, derivatives, c_p, μ_JT, viscosity, PCS; table against direct evaluation | CoolProp, standard control points | `gas/` (unit tests + reference files) | ms |
| T1 Element equation | Null residual on a manually calculated state, for each component and each branch; units; sign; symmetry under reversal | Closed-form formula, manually calculated in the test | `elements/*` | ms |
| T2 Derivatives | Automatic Jacobian and Hessian against finite differences, random points, including at junctions and branch boundaries | Finite differences | Generic test on the element trace | ms |
| T3 Structure | Contraction, components, rank, named error messages | Small graphs manually constructed | `assembly/structure.rs` | ms |
| T4 Analytical network | Case V1: closed-end solution from end to end | Closed-form formula | `tests/validation/v1_*` | < 1 s |
| T5 Invariants | Mass and energy balance per constituent; invariance with orientation (passive elements) and renumbering; bit-level determinism; results independent of operating mode or initial state | Property itself, on random networks (`proptest`) | `tests/properties/` | seconds |
| T6 Numerical verification | Convergence orders, conservation, waves (V3) | Theory, manufactured solutions | `tests/validation/v3_*` | seconds to minutes |
| T7 Inter-code comparisons | Case V4 against reference files from third-party tools | pandapipes, GasModels.jl, published benchmarks | `tests/validation/v4_*` | minutes |
| T8 Studies | NoVa, N-1, capacity, calibration on benchmark cases with known response; feasible point replayed in simulation | Calculable threshold, twin experiment | `studies/`, `nova/` | seconds |
| T9 Contract | Responses conform to OpenAPI v2; presence of `status` and `model_stamp`; units | Scheme | `gazflow-server/tests/` | seconds |
| T10 Path | Complete demonstration in the browser | Written scenario | front | minutes |
| TP Performance | Benchmarks from §5.3 | Numerical target | `benches/` | minutes |

Placement rules:

1. **A sentinel test per audit observation.** Each `A-…` receives a test named after it (`audit_a_c1_regulator_flow_equals_demand`), placed at the lowest possible stage. It fails on the old behavior. The correspondence table observation → test is in the audit.
2. **Boundary tests, not mid-point tests.** For any piecewise law: a test on each side and one on the boundary (Re = 2000 and 4000; zero flow; change of direction; `p₁ = p_consigne`; envelope limit; critical flow; time step falling on an event).
3. **Degeneracy tests.** Zero flow everywhere; network without demand; very short and very long pipes in the same network; elevation only with no flow (hydrostatic column, closed solution); 100% H₂; one single cell.
4. **Differential tests between kernel paths.** Steady-state = limits transient to constant data; thermal deactivated = isothermal; uniform composition = without quality tracking; 1 cell = out of n gas perfect; NoVa with fixed controls = simulation; EOS table = direct evaluation. These equalities cost little and catch most regressions.
5. **Targeted mutation tests.** For critical formulas (pipe law, isentropic height, regulator complementarity), verify once with `cargo-mutants` that the sequence kills mutations (constant, sign, exponent). A mutation that survives = a missing test. This is direct control of the defect detected in the audit: a green sequence on a false physics.
6. **No expected value from GazFlow** without cross-checking (D11). Snapshots (`insta`) are reserved for formats (parsers, exports), never for physical results.
7. **Three speeds.** `rapide` (T0 to T5, T8, T9; total duration less than 60 s; after each modification); `validation` (T6, T7, targeted mutation; upon each merge request); `nocturne` (large networks, 24 h transient, full TP, T10). A slow test is never disabled: it changes speed.
8. **No shared state between tests:** fewer environment variables modified in a test, fewer common files; tests run in parallel in any order.
9. **Minimal and readable test data.** School networks are built using a small set of factory components (`testkit` : `ligne()`, `y()`, `boucle()`, `station_sur_ligne()`), not copied from one test to another; expected values are commented with their calculation method.

## 9. Out-of-bounds and possible successors

- Comparison with SIMONE: requires test cases provided by an operator.
- Multi-instant state estimation with outlier detection (calibration is only realigned at batch L10).
- Proof of infeasibility (convex relaxations, global solver), integer optimization of network configurations.
- Dynamic optimization, leak detection, underground storage, LNG.
- Fast transient with convective term validated (pipe rupture).

## 10. Risks

| Risk | Mitigation strategy |
|---|---|
| Semi-smooth Newton method stagnates at a non-differentiable point (multiple components switching simultaneously) | Linear search; pseudo-transient continuation; explicit status with involved components; dedicated school cases at batch L5 |
| Cost of GERG-2008 | Three operating regimes from §5.3; measurement started at batch L2 |
| Singular system on real data (loops without pressure loss, pressures imposed twice) | Contraction and structural analysis (D13) prior to any computation |
| Box scheme in p² form is non-compliant | Order tests at batch L6; documented rollback to p-form |
| Third-party tools with different closure laws | Implement in GazFlow the closure laws of the third-party tool (pseudo-critical EOS, Nikuradse) for comparison |
| Duration of the dual maintenance (old / new kernel) | The old kernel is frozen from L0 (only truthfulness corrections allowed); API switch at batch L11 |
| GasLib-582 remains difficult | The plan does not guarantee convergence; it promises a honest status and a diagnosis (A-H1) |
