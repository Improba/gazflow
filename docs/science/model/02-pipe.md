# Isothermal pipes and passive components

Local unknowns are absolute pressures at both ends, in Pa, and signed mass flow rate `ṁ`, in kg/s. The positive sign follows the link direction. The steady-state assembly uses one cell per pipe by default. A refinement distributes the length and elevation difference among cells while preserving uniform flow. [Kernel Plan v2, §4.2, §4.3 and §5.1](../../plans/plan-noyau-v2.md)

## Momentum balance within a cell

For friction and gravity, the [hydraulic cell](../../../back/crates/gazflow-core/src/elements/pipe.rs) evaluates the volumetric density at the pressure `p_m` given by `PipeCell::property_pressure`.

```text
p_m = (2/3) · [p₁ + p₂ − p₁p₂ / (p₁ + p₂)].
χ = p_m / ρ(p_m, T, composition).
```

For two equal pressures, `p_m` takes their common value. In general, `p_m − (p₁ + p₂)/2 = (p₁ − p₂)² / [6(p₁ + p₂)]`. The difference is positive as soon as a pressure difference exists. The code always forms `χ` from density, including when the [table](01-gas.md) interpolates separately compressibility and density.

The gravitational term is integrated over the cell slope with `χ` constant and `g_0 = 9,80665 m/s²`. Noting `A = πD²/4`, the residual in Pa² is

```text
F = p₁² − exp(s)p₂² − χ L_e g(ṁ) ṁ / (D A² η²),
s = 2 g_0 (h₂ − h₁) / χ,
L_e = L expm1(s)/s.
```

The code forms `p₁² − p₂²` as `(p₁−p₂)(p₁+p₂)` and computes the gravitational complement with `expm1`. A series up to fourth-order term yields `expm1(s)/s` for `|s| < 10⁻⁶`, including its limit of 1 at zero slope. At zero flow, `p₂ = p₁ exp(−s/2)`. Cells compose exactly at `χ` and with constant friction, thus particularly for ideal gas at fixed temperature and viscosity under uniform slope. With a real gas, each cell reevaluates its properties. [Conventional acceleration of gravity, 3rd CGPM](https://www.bipm.org/en/committees/cg/cgpm/3-1901/resolution-2)

### Optional convective transport

The option `model_options.convective_term` is disabled by default. When activated in steady state, the cell subtracts from `F` the term

```text
2 p̄ L_e / (A² L) · (ṁ²/ρ₂ − ṁ²/ρ₁),
p̄ = (p₁ + p₂)/2,  ρᵢ = ρ(pᵢ, T, composition).
```

This expression corresponds to the convective inertial box with zero temporal derivative and uniform flow rate. For a startup from a steady-state calculation, maintain the same option, the same mesh, and the same physical data in both regimes. The API automatically applies the transient option to initialize its state. Explicitly declared quasi-steady-state transient cells follow their algebraic law without convection.

On the reference horizontal pipe (1 km, diameter 0.8 m, ideal gas at 300 K, inlet at 30 bar absolute), the option changes the outlet pressure by less than 0.002 Pa at a flow rate of 10 kg/s, corresponding to approximately 1 m/s. At 450 kg/s with 100 m cells, the outlet pressure differs from an independent steady-state differential equation integration by less than 1 Pa. The first inertial step under constant conditions preserves pressures at 10⁻⁵ Pa and flow rates at 10⁻⁹ kg/s accuracy. [Steady state and transient tests](../../../back/crates/gazflow-core/tests/steady_convection.rs)

## Friction, viscosity, and outputs

For the [dynamic laws](../../../back/crates/gazflow-core/src/elements/friction.rs), `Re = 4|ṁ|/(πDμ)`. The default turbulent law is Colebrook-White.

Darcy friction is evaluated in the form `g(ṁ) = λ|ṁ|`. Up to `Re = 2000`, `g = 16πDμ` is derived from Hagen-Poiseuille. The product `gṁ` is therefore exactly linear and differentiable in the neighborhood of zero flow rate. Between `Re = 2000` and 4000, the quintic transition `6t⁵ − 15t⁴ + 10t³`, with `t = (Re − 2000)/2000`, blends the laminar and turbulent values of `g`. The weight, slope, and curvature match at both ends. The efficiency factor `η` divides the coefficient by `η²`. [Kernel plan v2, §4.2](../../plans/plan-noyau-v2.md#42-pipe-steady-state)

On the turbulent branch, [Colebrook-White](../../../back/crates/gazflow-core/src/elements/friction.rs) uses up to five Newton iterations in `1/√λ` initialized by Hofer. Scalar and first-order evaluations stop early only if two successive iterates have exactly the same bits, including every gradient entry and the signs of zeros. The deterministic update would reproduce that state. Second-order evaluations retain all five iterations. The [derivative check](../validation/benchmarks/d14-full-networks/friction85/README.md) compares both the previous implementation and implicit differentiation. Hofer can also serve as an explicit closure. Nikuradse uses the fully rough limit of Colebrook, which requires positive roughness. The pandapipes 0.12.0 cross-check variant supplements `64/Re` with the gas term `[2 log₁₀(D/k) + 1,14]⁻²`. A constant Darcy factor is available for analytical references. [Colebrook](https://doi.org/10.1680/ijoti.1939.13150) · [Pambour et al., equations 8 and 9](https://pure.rug.nl/ws/portalfiles/portal/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=6) · [pandapipes 0.12.0 source](https://github.com/e2nIEE/pandapipes/blob/v0.12.0/src/pandapipes/pf/derivative_toolbox.py#L75-L81)

The branches `Constant`, `Frictionless`, and `PandapipesNikuradse` apply over the entire range of flow rates without quintic connections. The first provides `g = λ|ṁ|` with `λ` prescribed; the second provides `g = 0`. The third adds both laminar and rough contributions for all Reynolds numbers.

Tests compare the solution against the implicit Colebrook residual and against the two published Moody graphical readings. They separately verify the derivatives at both connections. [Moody, examples 1 and 2](https://ocw.camins.upc.edu/materials_guia/250336/2020/MoodyLFpaper1944.pdf#page=4)

The differentiable viscosity evaluation uses the EOS density. In direct evaluation, Newton uses the density derivative returned by the EOS. The second-order evaluation of an external EOS approximates curvature from this derivative using centered differences around `p_m ± p_m·ε_machine^(1/3)`. It requires two additional states within the domain. A configured table provides the slope and curvature of its interpolant with the corresponding composition. [Gas models and transport](01-gas.md)

[Mesh diagnostics](../../../back/crates/gazflow-core/src/assembly/system/results.rs) use the steady-state flow rate or, in transient mode, the signed average `(ṁ₁ + ṁ₂)/2`. Density, viscosity, Reynolds number, effective Darcy factor, signed velocity, and absolute Mach number are evaluated at `p_m`. The Mach number uses the sound speed provided by the EOS. The singular factor is absent at zero flow rate or when `g/|ṁ|` exceeds the numerical range. The friction product remains finite.

The warnings regarding the declared speed threshold and a Mach number exceeding 0.2 use the same diagnostic flow rate, with properties recalculated at `min(p₁, p₂)`. A warning may thus accompany a published Mach number below 0.2. When port flows differ, these controls do not bound the two port velocities. The Courant control, in contrast, uses each port flow rate and the wave speed of the storage law (`c_T` in isothermal conditions, `c_s` otherwise).

## Components with fixed state

An open valve and a short pipe impose the same pressure at both ends. A closed valve imposes a zero flow. Their states are provided at assembly time.

For a dimensionless drag coefficient `ζ`, the local loss is `ζṁ√(ṁ²+ε²)/(2ρ_amont A²)`. The upstream side follows the sign of the flow. Smoothing uses `ε = 10⁻¹⁰ ṁ_ref`. At `|ṁ| ≥ 10⁻⁶ ṁ_ref`, the relative variation of the magnitude is at most `5 × 10⁻⁹`. The loss is exactly zero when `ṁ = 0`.

The [fixed loss resistance](../../../back/crates/gazflow-core/src/elements/passive.rs) in GasLib has a magnitude equal to the declared pressure `ξ` in Pa. It follows the flow direction. The core regularizes the sign in the residual `Δp − ξ·ṁ/√(ṁ²+ε²)`, using the same `ε = 1e-10·ṁ_ref` as the resistance in `ζ`. At zero flow, `Δp = 0`. A branch without demand takes the source pressure regardless of arc direction, and no pressure depends on orientation. From `|ṁ| ≥ 1e-6·ṁ_ref`, the loss is equal to `ξ` within `5e-9` relative accuracy. The derivative with respect to flow is non-zero near zero (`−ξ/ε` at origin) and practically zero beyond. The structural rank ignores this derivative. A fixed loss between two pressure boundaries leaves the flow indeterminate and remains flagged as improperly posed. [GasLib description of resistances](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=10) · [Tasseff et al., equations 10a and 10b](https://doi.org/10.1016/j.compchemeng.2022.108032)

The [terminal losses of regulators](03-elements.md#regulator-in-service) follow their own closure law.

## Transient isothermal cell

The [box cell](../../../back/crates/gazflow-core/src/transient/pipe.rs) carries an absolute pressure and a directed mass flow rate at each of its two ports. For a cell of length `Δx`, the stored mass in kg and the implicit Euler residual in kg/s are

```text
ρ₁ = ρ(p₁, T, composition)       ρ₂ = ρ(p₂, T, composition)
M = A Δx (ρ₁ + ρ₂) / 2
F_masse = (Mⁿ⁺¹ − Mⁿ)/Δt + ṁ₂ⁿ⁺¹ − ṁ₁ⁿ⁺¹ = 0
```

`PipeHistory::linepack_kg` adds two half-volumes. The mass balance preserves the accepted densities from the previous time step. If adjacent cells transport different gases, the same pressure point may carry two historical densities, one for each side of the interface. [Box cell form and port conditions, Fokken et al., §3.2](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0)

### Mass defect reporting

A resolved continuity near a bend leaves a tiny defect at each time step. Defects of the same sign accumulate over hundreds of steps. When the continuity tolerance is at most 64 machine epsilon and composition is not tracked, each cell retains the defect `Dⁿ`, in kg, left by published densities and flow rates. For Euler implicit scheme,

```text
F_masse = (Mⁿ⁺¹ − Mⁿ + Dⁿ)/Δt + ṁ₂ⁿ⁺¹ − ṁ₁ⁿ⁺¹ = 0
Dⁿ⁺¹ = Mⁿ⁺¹ − Mⁿ + Dⁿ + Δt (ṁ₂ⁿ⁺¹ − ṁ₁ⁿ⁺¹)
```

`D` accumulates the defect from the beginning and the next time step absorbs it. With TR-BDF2, it follows the same combination of past states as mass. It becomes part of the restart state (`pipe_mass_defect_kg`). With other tolerances or with composition tracking, `D` is absent and the equation remains as in the previous paragraph. [Test on 582 nodes](../validation/planning/report55/README.md) · [Test](../../../back/crates/gazflow-core/tests/transient_mass_carry.rs)

The [TransHyDE comparison](../validation/transhyde/README.md) distinguishes the sensitivity of `ρ(p_m)`, the [two-port inventory](../../../back/crates/gazflow-core/examples/transhyde_stock.rs), and the [end pressure](../../../back/crates/gazflow-core/examples/transhyde_pressure.rs). Inventory calculation imposes terminal states and normalizes against a reference scenario. Pressure calculation solves `PipeCell::residual = 0` on an equivalent horizontal pipe filled with pure H₂ at 283.15 K using GERG and `λ = 0,01`. The equivalent length is adjusted per pipe in case 3. Case 2 is used to compare the second pressure. These local comparisons exclude the network coupling and time integration from their scope.

For Euler implicit scheme, `Δṁᵢ = ṁᵢⁿ⁺¹ − ṁᵢⁿ` is a flow rate variation in kg/s. In the steady-state residual `F`, `L` is replaced by `Δx` and `g(ṁ) ṁ` by `[g(ṁ₁) ṁ₁ + g(ṁ₂) ṁ₂]/2`. Both contributions use the viscosity at `p_m`. Letting `F_ports` denote the result, the inertial box is written

```text
p̄ = (p₁ + p₂)/2            Δx_e = Δx expm1(s)/s
I = p̄ Δx_e / A
F_mouvement = F_ports − I (Δṁ₁ + Δṁ₂)/Δt
              − C 2 I (ṁ₂²/ρ₂ − ṁ₁²/ρ₁)/(A Δx) = 0
```

The coefficient `C` equals one with convection and zero otherwise. Outside historical flow values, all terms are evaluated at the new time instant. At uniform and constant flow, the residual reaches the steady-equation of state with the same convection option. [Equations of the plane §4.3](../../plans/plan-noyau-v2.md#43-pipe-transient-regime-isothermal-euler)

By default, all pipes retain inertia. The core option [`TransientConfig::quasi_steady_below_m`](../../../back/crates/gazflow-core/src/transient/study.rs) reserves algebraic head loss to pipes of one cell length or shorter than the threshold. These pipes retain their inventory. The frictionless model is a distinct closure for acoustic references. Local tests verify inertia, storage, orientation with or without convective transport, and the steady-state limit on an inclined pipe. [Storage ADR](../../architecture/adr/l6-stockage-conduites-courtes.md) · [Local oracles](../../../back/crates/gazflow-core/tests/transient_box.rs)

The isothermal sound speed in the box scheme is `c_T = [(∂ρ/∂p)_(T,x)]^(-1/2)`. Continuity and momentum give characteristics `±c_T` without convective transport and `u ± c_T` with convective transport. For the implicit step, each cell requires a duration strictly greater than `Δx / (2 min|λ|)`, where the minimum is taken over both characteristic speeds at both ports. The check requires `|u| < c_T` at each port even when convection is disabled. A cell with algebraic momentum follows the storage balance and has no wave characteristic of its own. [Kolb, Lang and Bales](https://link.springer.com/article/10.1007/s11075-009-9287-y) · [Acoustic qualification](../validation/transient/l6-synthetic.md)

### Thermal relaxation storage

Isothermal storage `ρ(p, T_réf)` is suitable for a day-long operation: pressure varies slowly and the gas exchanges heat with the wall. During a sudden closure or opening, the gas is compressed or expanded faster than it can exchange heat: compression is adiabatic and the true wave speed is `c_s = (∂p/∂ρ)_s^(1/2)`. For methane GERG at 288.15 K, `c_s/c_T` equals 1.20 at 40 bar (430 vs. 357 m/s), 1.26 at 70 bar (427 vs. 339 m/s), and 1.32 at 100 bar (433 vs. 328 m/s). The Joukowsky overpressure `ρ c Δv` and the round-trip times `2L/c` depend on it in the same proportion.

The default law, `model_options.pipe_storage: thermal_relaxation`, provides both bounds with a single physics model, without tuning; `isothermal` remains available as a reference closure. With coupled thermodynamics, the same relaxation follows the thermal model exchange of the study ([below](#coupled-thermal-analysis)). Each side of the cell carries a temperature difference `θ = T_gaz − T_réf`, restart state (`pipe_cell_temperature_offset_k`, one pair per cell, zero at steady state). The energy of the gas at low Mach number, without dissipation or advection of `θ`, with a wall held at `T_réf`, gives

```text
dθ/dt = κ_s dp/dt − θ/τ          κ_s = (∂T/∂p)_s = −T (∂ρ/∂T)_p / (ρ² c_p)
ρ_stock = ρ(p, T_réf + θ)
```

For `τ → ∞`, `θ` follows isentropic behavior and the storage slope is `1/c_s²`; for `τ → 0`, `θ = 0` and the slope is `1/c_T²`. The momentum closure (friction, gravity, inertia) maintains the reference temperature; the storage density also enters the convective flow when it is active.

**Discretization.** On an implicit stage whose time instant is at `Δt` of the accepted state `(p⁰, θ⁰)` that provides its history, the stage employs

```text
E = exp(−Δt/τ)        G = (1 − E) τ/Δt     (G → 1 si Δt ≪ τ, G → τ/Δt si Δt ≫ τ)
θ(p) = E θ⁰ + G [κ (p − p⁰) + ½ κ′ (p − p⁰)²]
```

For a linear pressure ramp, `E θ⁰ + G κ (p − p⁰)` is the exact solution when `κ` is constant. The `κ′` term is exact only in the adiabatic limit: at `κ` linear in `p`, the exact solution provides coefficient `(1 − G) τ/Δt` instead of `½ G`. Both values equal `½` for `Δt ≪ τ`; for `Δt ≫ τ`, `½ G` is half of that. Relative to the linear term, the error is at most `½ |κ′/κ| |p − p⁰|` (0.8% of this term at `Δt = τ/10`, 8% at `Δt = τ`, 40% at `Δt = 10 τ`), thus for methane (`|κ′/κ| ≈ 0,7/p`), less than `0,35 |p − p⁰|/p⁰` of the error generated on the stage; when `Δt ≫ τ`, this error is itself reduced by a factor of `τ/Δt`. Recorded as of December 25, 2026, without change to the code.

Along the isentrope (difference before, one additional EOS state), `κ`, `τ` and `κ′ = dκ/dp` are evaluated once per side of the cell and per stage at `(p⁰, T_réf + θ⁰)`, not at each Newton iteration. `E` and `G` use `expm1` and their exact limits (`τ = ∞`: `E = G = 1`; `τ = 0`: `E = G = 0`). The duration `Δt` is the time separating the historical state from the stage instant: `Δt` in Euler; in TR-BDF2, both stages receive weight `γΔt/2`, but the trapezoidal rule spans from `tⁿ` to `tⁿ + γΔt` (`2 × γΔt/2`) and the BDF stage goes from the intermediate state to `tⁿ + Δt` (`(1 − γ)Δt = √2 × γΔt/2`) ([`StageScheme::elapsed_seconds`](../../../back/crates/gazflow-core/src/transient/integrator.rs)). The error is thus integrated by a dedicated exponential scheme, distinct from the TR-BDF2 combination applied to stored volumetric densities.

In Newton, `ρ(p) = ρ(p, T_réf + θ(p))` and `dρ/dp = (∂ρ/∂p)_T + (∂ρ/∂T)_p dθ/dp` are computed using dual numbers; the second-order curvature is a centered difference of this slope. Without a table, one EOS state per port and per evaluation is sufficient. With an associated isothermal table, the value is `ρ_table(p) + [ρ(p, T_réf + θ) − ρ(p, T_réf)]`, requiring two EOS states to remain consistent with the interpolant. When `θ(p)` is exactly zero (steady-state start at constant pressure, or `G = E = 0`), the value matches the isothermal storage value bit by bit: a steady state remains steady. At acceptance, `θ(pⁿ⁺¹)` is stored in the state; the stored volumetric density is that of this `θ`, so that a restart reuses the same bits. For a homogeneous gas, both sides of a shared point have the same history, same flow rate, and same law, thus the same `θ`; with composition tracking, each side retains its own value. The isothermal shortcut for an ideal gas `ρ = p/χ` is reserved for isothermal storage. The inverse Courant control and default cell use the fastest possible wave speed, `c_s(p, T_réf)` read from the EOS or table; the subsonic control `|u| < c` retains the slowest, `c_T`.

**Stage-by-stage developed correction.** With a linked table, the exact form requires two EOS states per port at each Newton evaluation. However, on a stage and for a port, the correction `C(p) = ρ(p, T_réf + θ(p)) − ρ(p, T_réf)` depends only on `p`. It is replaced, once per node and per stage, by its second-order expansion around `p⁰`:

```text
C(p) ≈ C(p⁰) + C′(p⁰) (p − p⁰) + ½ C″ (p − p⁰)²
C″ = [C′(p⁰ + h) − C′(p⁰)] / h        h = p⁰ ε^(1/3)
```

The value and slope at `p⁰` are those of the exact form; the curvature is the difference between exact slopes. Newton reads the value, slope, and curvature of the same polynomial. The construction costs three to four EOS states (two in `p⁰`, one if `θ(p⁰) = 0`, two in `p⁰ + h`). If `θ(p)` is identically zero, it incurs no cost and the correction is zero. In `p = p⁰`, the density is accurate to the last bit compared to the exact form; a steady state remains steady. Beyond `|p − p⁰| > 3·10⁻³ p⁰` ([`EXPANSION_RADIUS`](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)), the exact form resumes. The third-order remainder is approximately `0,3 (Δp/p⁰)³` of the molar volume of methane GERG, from 20 to 100 bar, for `θ⁰` from 0 to 30 K and `τ` infinite or equal to the stage duration. It amounts to 3.2·10⁻¹⁰ at 0.1%, 8.5·10⁻⁹ at 0.3%, 3.2·10⁻⁷ at 1%, and 4.1·10⁻⁵ at 5%. The radius places this error below Newton’s relative tolerance (10⁻⁸). At `θ⁰ = 0` and `τ = ∞`, it is 2.7 times the third-order remainder already committed by `θ(p)`’s quadratic along an isentrope (1.2·10⁻¹⁰ at 0.1%, 3.2·10⁻⁹ at 0.3%). Without a table, the exact form requires only one EOS state per evaluation-no more than the isothermal density itself: the expansion provides nothing and is not used. The exact form remains accessible for comparison via `TransientConfig::exact_relaxed_storage`, an internal adjustment absent from the studied API.

**Thermal rows of the table.** The pressure expansion still requires six EOS states per point and stage (two for the response, four for the expansion). For an isothermal table tied to a source, thermal rows are therefore computed at its pressure nodes and at temperatures `T_j = T_réf + j Δ`, `Δ = 1 K`, `|j| ≤ 6`. Each row gives `D_j = ρ(p, T_j) − ρ(p, T_réf)` (zero on the reference row), `ρ_T = (∂ρ/∂T)_p`, `ρ_TT = (∂²ρ/∂T²)_p`, `κ_s` and `∂κ_s/∂T` at `T_j`, together with their pressure slopes. Temperature and pressure derivatives are centered differences of the analytical EOS derivatives with step `x ε^(1/3)`. This requires nine states per node on the reference row and twelve on the other rows. A row is computed at its first access, once per table. A slowly varying day accesses only one row. Each quantity is interpolated in pressure with a cubic Hermite polynomial. As long as `|θ| ≤ 6 K` ([`TABULATED_OFFSET_LIMIT_K`](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)), the stage response and storage correction follow without an EOS evaluation. Within 0.2 K of the nearest `j` row ([`NEAR_LINE_K`](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)), with `δ = θ − j Δ`, this requires only one row:

```text
κ = κ_j(p⁰) + κ_T δ⁰        κ′ = κ_p + κ_pT δ⁰ + κ κ_T
ρ = ρ_table + D_j + ρ_T δ⁰ + ½ ρ_TT δ⁰²,  (∂ρ/∂T)_p = ρ_T + ρ_TT δ⁰   (temps d'échange)
C(p) = D_j(p) + ρ_T(p) δ(p) + ½ ρ_TT(p) δ(p)²
```

Further away, between the two lines `k` and `k + 1` enclosing `θ`, each pair (quantity, temperature derivative) is interpolated in temperature using a cubic Hermite polynomial, continuous across lines with its derivative: `(D, ρ_T)` for correction, volumetric density, and `(∂ρ/∂T)_p` for exchange time, `(κ, κ_T)` and `(κ_p, κ_pT)` for response. The slope and curvature of `C` are the total derivatives in `p` of the same expression. Viscosity comes from a pre-computed correlation in the table, so that exchange time does not require any EOS state. For `θ = 0`, the correction is strictly zero. Beyond 6 K, the previous path is resumed: EOS response followed by pressure expansion.

For methane GERG from 20 to 100 bar between pressure nodes, the deviation of `C` from the exact form, referenced to density, amounts to 5.9·10⁻¹³ at 0.01 K, 6.0·10⁻¹⁰ at 0.1 K, and 4.8·10⁻⁹ at 0.2 K (remainder of third order in expansion near a line, approximately `6·10⁻⁷ (δ/1 K)³`), then up to 5.5·10⁻¹⁰ between lines from 0.21 to 6 K (5.0·10⁻⁹ at 1.2 K, again near a line). It remains everywhere below the Newton relative tolerance (10⁻⁸), without any constraint on the pressure deviation across stages. The rise of `θ` over 1 bar deviates from the EOS response by less than 4.1·10⁻⁶ near a line and by 1.8·10⁻⁷ between lines (intrinsic deviation from the EOS response before `κ′`). Previous versions stopped at `|θ| ≤ 0,2 K`; a shock of several kelvins eventually returned to the exact form.

The stage response (`κ`, `κ′`, `τ`) and the expansion are computed once per shared point: for a homogeneous gas, the outlet of a cell and the inlet of the next cell have the same pressure, the same deviation, the same flow rate, and the same pipe. [Relaxation](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs) · [Assembly](../../../back/crates/gazflow-core/src/assembly/system/transient.rs)

**Gas-wall exchange time.** The wall and the floor are held at `T_réf`, an assumption already embedded in the isothermal model. For a pipe with internal diameter `D` and cross-sectional area `A`,

```text
1/τ = 4 h / (ρ c_p D)        h = max(h_forcé, h_libre, h_conduction)
1/τ_forcé = g(ṁ) Pr^(−2/3) / (2 A ρ D)          (Re > 2 000)
1/τ_libre = 4 Nu_libre μ / (Pr ρ D²)     Nu_libre = 0,13 Ra_D^(1/3)
Ra_D = g₀ β |θ⁰| D³ Pr / ν²       β = −(∂ρ/∂T)_p / ρ      ν = μ/ρ
1/τ_conduction = 4 × 5,783 μ / (Pr ρ D²)
```

- Forced convection: Chilton and Colburn analogy with core friction, `St = (λ/8) Pr^(−2/3)`; `g(ṁ) = λ|ṁ|/η²` is the effective Darcy weight of the [friction law](../../../back/crates/gazflow-core/src/elements/friction.rs), with efficiency included. In laminar flow (`Re ≤ 2 000`), the analogy does not hold and the term is omitted: conduction and free convection take over. A pipe declared without friction has no forced convection. (A. P. Colburn, *Trans. AIChE* 29, 1933; T. H. Chilton and A. P. Colburn, *Ind. Eng. Chem.* 26, 1934)
- Free turbulent convection of gas at rest: McAdams correlation `Nu = 0,13 Ra^(1/3)` (*Heat Transmission*, 3rd ed., 1954), with deviation `|θ⁰|` from the accepted state.
- Pure conduction layer in an isothermal cylinder: `Nu = j₀,₁² ≈ 2,405² = 5,783`, the slowest decay mode.
- Conductivity `k = μ c_p / Pr` with `Pr = 0,8` constant ([`GAS_PRANDTL`](../../../back/crates/gazflow-core/src/elements/pipe/relaxation.rs)); for methane at 288 K, `Pr` varies from 0.72 to 1 bar at 0.87 to 70 bar.

For methane GERG at 70 bar in DN500: `τ ≈ 44 s` to 20 kg/s (`h ≈ 425 W/(m²·K)`), `τ ≈ 6 min` at rest with `θ = 1 K`, `τ ≈ 10 h` in pure conduction. The relaxation length `u τ = 2D Pr^(2/3)/λ`, of the order of 170 diameters (90 m here), is small compared to the mesh cells: this allows neglecting the advection of `θ`. `TransientConfig::exchange_time_factor` multiplies `τ` for sensitivity tests (1 by default); it has no effect in coupled thermal simulations.

### Coupled thermal analysis

With `model_options.thermal`, the gas temperature is raised by the transport lots ([thermal coupling](05b-transient-thermal-coupling.md)), which adds at each accepted step the pressure work and the exchange with the ground or wall. The hydraulic stage then follows the same relaxation, but using the transport exchange law, not the film correlations:

```text
θ(p) = E θ⁰ + (1 − E)(T_paroi − T_lots) + G [κ (p − p⁰) + ½ κ′ (p − p⁰)²]
ρ_stock = ρ(p, T_lots + θ(p))
τ_U = ρ c_p D / (4 U)      U global vers T_sol (U = 0 : τ = ∞, E = G = 1)
τ_f = ρ c_p D / (4 h_f)    modèle radial, vers la paroi de la maille
```

- `T_lots` is the temperature of the cell read from the transport lots, displaced by the stage flow rates **without** pressure work or exchange (`TransportState::advance_thermal_advection`) and inverted at the accepted state pressure; it replaces `T_réf`. The deviation `θ` is referred to this gas: zero at the start of each accepted step, since the transport has already stored in the lots the work and exchange of the step; at the BDF stage of TR-BDF2, it is the deviation of the intermediate stage.
- `U` is the global pipe coefficient (`pipe_heat_transfer_w_m2_k`, imported or default) and `T_sol` its wall temperature; in radial model, `h_f = 1/(π D R_gaz-paroi)` takes over the gas-wall resistance from transport (film `gas_film_w_m2_k` and half of the steel internal surface) and `T_paroi` is the wall temperature of the cell at the accepted state, fixed on the step. `ρ`, `c_p`, `κ`, `κ′` are evaluated at `(p⁰, T_lots + θ⁰)`.
- The transport accounts only for energy: the work `∫V dp` of the step, the exchanges, and the residual `u + gz` remain those from [05b](05b-transient-thermal-coupling.md#pressure-work-and-step-balance). The relaxed storage is a volumetric density closure; since the stage lots no longer receive predicted work, the work is not counted twice.

The stage and transport thus describe the same exchange (for global `U`, the same exponential, `ExponentialProfile`, with work as uniform source; in radial model, the transport separates work and exchange and evolves the wall). The deviation between the volumetric density stored at the end of the step and that of the lots at the start of the next step, `ρ_mém/ρ(pⁿ, T_lots) − 1`, does not exceed the truncation error. Drainage of a closed pipe of 100 m, DN600, perfect gas at 30 bar, 2 kg/s for 60 s, `U = 10 W/(m²·K)`, cooling of 18.7 K, TR-BDF2:

| Step | Coupled relaxation | Isothermal (old rollback) |
|---|---|---|
| 12 s | 4.9·10⁻⁵ | 6.4·10⁻³ |
| 6 s | 1.4·10⁻⁵ | 3.2·10⁻³ |
| 3 s | 6.2·10⁻⁶ | 1.6·10⁻³ |

The remaining error comes from the uniform gas in the parcel facing both sides, each with its own pressure variation, and from `κ` and `τ` fixed at the stage level.

An explicit demand for `pipe_storage: isothermal` with `thermal` preserves the previous behavior: storage `ρ(p, T_pred)` with predicted lots at the stage time step, pressure work included at the rate of the last accepted step. `isentropic` remains rejected with `thermal`.

**Tests.** [Thermal coupling](../../../back/crates/gazflow-core/tests/transient_thermal_coupling.rs) · [Exact fillings](../../../back/crates/gazflow-core/tests/transient_filling_exact.rs) · [Sudden closure](../../../back/crates/gazflow-core/tests/transient_isentropic_storage.rs)

- Adiabatic filling of a 1 km, DN1000 line, with ideal gas at 30 bar, 340 K gas entering gas at 300 K, `U = 0`, and an exact solution of 43.45 bar. With predicted coupling, the errors are 1 721, 445, 110 and 25 Pa at 120, 60, 30 and 15 s, with second-order convergence (compared with 7 899, 1 976, 496 and 125 Pa in the isothermal case). With lagged coupling, the error falls from 7 997 to 700 Pa with first-order convergence (10 546 Pa at 15 s in the isothermal case).
- Cooling of a closed conduit at constant volume (`U = 10`, exact solution 283.045 K): 5.7·10⁻³, 1.5·10⁻³, 3.7·10⁻⁴ and 9.3·10⁻⁵ K, second order, identical in both predicted and delayed coupling (vs. 0.051 to 0.00073 K in predicted isothermal case, 0.640 to 0.068 K in delayed case, first order). The energy balance (`u + gz`, enthalpy, work against `∫V dp`) closes at `1e-10` on each time step.
- Isothermal limit: drainage above with `U = 10⁵ W/(m²·K)` and the ground at gas temperature; final pressure differs by 0.5 Pa from isothermal storage, versus 155 kPa with `U = 0`.
- Sudden closure GERG above with coupled thermal and `U = 0`: jump of 43,517 Pa against `ρ c_s Δv = 43 503 Pa` (+0.03%) and 43,528 Pa in isentropic storage; return in 9.47 s (`2L/c_s` = 9.37 s).
- Restart: three TR-BDF2 steps resumed from the serialized state recover the continuous calculation bit by bit; each accepted state has zero deviations.

**Tests.** [Thermal relaxation](../../../back/crates/gazflow-core/tests/transient_thermal_relaxation.rs)

- Limits. For `τ = ∞` and a compressed perfect gas between 50 and 60 bar in 5, 10 and 20 steps, the deviation from `T ∝ p^(R/c_p)` is 1.06·10⁻³, 2.61· 10⁻⁴ and 6.50·10⁻⁵ K for `θ = 12,19 K`: order 2.01. On the GERG closure below, `τ = ∞` reproduces the original isentropic profile to within 3.4·10⁻⁸. For `τ = 0`, pressures and volumetric densities are those of the isothermal storage to the bit; for `τ × 10⁻¹²`, to within 2·10⁻⁹.
- Sudden closure on a 2 km pipe, DN500, methane GERG at 70 bar and 288.15 K, 20 kg/s closed abruptly at the downstream end, 40 cells, Courant step of 2 at `c_T` (2.5 at `c_s`); wall jump detected at 0.4 cell traversal, isothermal, `ρ c_s Δv = 43 503 Pa`:

| Storage | Wall jump (Pa) | Deviation from `ρ c_s Δv` | Measured return (s) |
|---|---|---|---|
| Isothermal, no friction | 34 553 | −20.6 % | 11,92 (`2L/c_T` = 11,79) |
| Isentropic, no friction | 43 528 | +0.06 % | 9,50 (`2L/c_s` = 9,37) |
| Relaxation, no friction | 43 465 | −0.09 % | 9.50 |
| Isothermal, Colebrook | 35 309 | −18.8 % | 12.03 |
| Relaxation `τ/3`, Colebrook | 44 142 | +1.47 % | 9.59 |
| Relaxation `τ`, Colebrook | 44 365 | +1.98 % | 9.59 |
| Relaxation `3τ`, Colebrook | 44 441 | +2.16 % | 9.59 |
| Isentropic, Colebrook | 44 479 | +2.24 % | 9.59 |

  Without friction, there is no forced convection; free convection (`τ ≈ 450 s` for `θ ≈ 0,5 K`) already removes 0.15% from the adiabatic jump. With friction, the jump exceeds `ρ c_s Δv` due to line filling ("line packing") and forced convection (`τ ≈ 45 s`), which removes 0.26%. The accumulated balance defect remains below 3.4·10⁻¹⁶ of the storage with a continuity tolerance at rounding.
- Closed volume of 200 m, DN500, filled at 10 kg/s for 20 s then at rest: `θ` rises to 11.5 K and pressure exceeds its isothermal value at equal mass by 2.97 bar. Pressure recovers toward that value: 12.2% of the deviation remains at 5 min, 0.3% at 30 min, 18 Pa at 2 h (step of 10 s, then 120 s after 30 min). An independent integration of the closed volume (fixed mass, `dθ/dt = −θ / (τ (1 + κ (∂ρ/∂T)_p/(∂ρ/∂p)_T))`, Runge-Kutta 4 at 1 s) yields 12.6%, 0.29% and 18.5 Pa. The deviation, 0.4% of the initial deviation with 10 s steps (1.2% with 30 s), arises from `τ(θ)` fixed on each stage: first-order error in `Δt`, which concerns only free convection.
- Slow limit: 40 km, DN600, 70 bar upstream, suction rate increased from 30 to 60 kg/s over 3 h, step of 300 s for 6 h. The deviation from isothermal remains below 76 Pa on downstream pressure (0.033% of a 2.3 bar drop) and below 11 kg on storage (0.14% of 8 t released); `|θ|` does not exceed 0.007 K.
- Restart: A restart from a serialized state is identical bit by bit to the same restart from a memory state, and differs from the continuous calculation only by the reuse of sparse factors, and is within 5·10⁻¹⁴ of the continuous solution. A state with discrepancies is rejected by the other laws and leads to a false length.
- Sensitivity, one-minute maneuver: 10 km, DN500, 70 bar, 20 kg/s linearly reduced to zero over 60 s, 25 cells, time step of 3 s. Wall pressure downstream minus initial pressure, in Pa:

| Storage | 60 s | 120 s | 300 s | 600 s |
|---|---|---|---|---|
| Isothermal | 44 328 | −1 657 | 29 192 | 11 865 |
| Relaxation `τ/3` | 44 132 | 4 065 | 10 093 | 15 912 |
| Relaxation `τ` | 44 272 | 5 186 | 8 025 | 17 056 |
| Relaxation `3τ` | 44 438 | 5 887 | 7 141 | 17 778 |
| Isentropic | 44 561 | 6 318 | 6 629 | 18 218 |

  After the maneuver, relaxation remains between the two bounds and varies in the direction of `τ`. The uncertainty of correlations, approximately ±30%, corresponds here to less than ±2 kPa on an oscillation of ±45 kPa, while the isothermal assumption shifts the oscillation phase by several tens of kPa.
- Path without EOS versus exact form, GERG isothermal table linked (241 points from 1 to 250 bar). The path reads the thermal lines for `|θ| ≤ 6 K` and the pressure development beyond. During the abrupt closure with friction above (`θ ≈ 0,5 K`), both forms yield the same jump (44 364.7 Pa). Maximum relative deviations amount to 1.1·10⁻⁸ on pressures and 8.2·10⁻⁹ on volumetric densities, and `|Δθ|` remains below 8.4·10⁻⁷ K. During the closed volume filling (10 kg/s for 20 s from 50 bar, increase of 18%, `θ = 10,8 K`, followed by 5 min at rest), time steps of 0.25 s (0.2% per step) yield 3.6·10⁻⁹, 2.6·10⁻⁹ and 9.7·10⁻⁷ K; time steps of 1 s (0.9% per step) yield 3.2·10⁻⁹, 2.5·10⁻⁹ and 7.5·10⁻⁷ K.
- Computation time, table linked, optimized compilation, average over ten runs after a warm-up run on the same node (test `storage_forms_cost_on_closure_and_filling`, default ignored): abrupt closure reference (40 cells, 50 steps) and closed volume filling (4 cells, 80 steps of 0.25 s followed by 30 steps of 10 s) at 10 kg/s (`θ` up to 10.8 K) and at 4 kg/s (`θ` up to 4.9 K). Computation times vary between 10 and 20% from one series to another.

| Storage | Closure (ms) | Filling at 10 kg/s (ms) | Filling at 4 kg/s (ms) |
|---|---|---|---|
| Isothermal | 12.7 to 15.6 | 4.9 to 5.8 | 4.3 to 5.1 |
| Relaxation, exact form | 139 | 77 to 82 | 67 to 71 |
| Rapid relaxation, line at `T_réf` only (before) | 30.8 | 14.1 | 13.2 |
| Rapid relaxation, lines up to 6 K | 16.4 | 11.1 | 7.5 |

  Filling at 10 kg/s exceeding 6 K: the end of the rise resumes the EOS path, resulting in a smaller gain. On day D14 below, `|θ|` remains below 0.01 K: only the reference line is read, the trajectory and the 2,817 GERG states remain unchanged bit by bit, and the duration stays between 12.2 and 12.3 s, compared to 7.9 to 8.1 s in the isothermal case on the same node.

**Historical cost.** This series precedes the [correction of density reuse and the new D14 reading](newton57.md). It covers day D14 of GasLib-135 (3,533 cells, 3,674 points, isothermal GERG table, adaptive TR-BDF2, 288 time steps, 1,728 stages, two threads, one variant per node on the same node):

| Storage | Duration (s) | GERG states | Newton assemblies | Responses (s) | Accepted states (s) | Assemblies (s) |
|---|---|---|---|---|---|---|
| Isothermal | 8.2 | 1 728 | 6 673 | 0.8 | 0.4 | 4.3 |
| Relaxation, exact form, before | 120.8 | 158.4 M | 10 020 | 17.1 | 15.6 | 83.8 |
| Relaxation, exact form, shared points | 106.8 | 146.7 M | 10 020 | 9.0 | 14.8 | 79.0 |
| Relaxation developed in pressure | 36.1 | 38.1 M | 10 021 | 25.0 | 0.5 | 7.0 |
| Tabulated relaxation at `T_réf` | 13.8 | 2 817 | 10 020 | 2.1 | 0.7 | 7.6 |
| Tabulated relaxation, one factorization per stage type | 12.4 | 2 817 | 8 216 | 2.2 | 0.7 | 6.4 |

The "before" line precedes point sharing: the stage response was previously computed twice per interior point. With the table, only the 1,089 thermal states remain, computed once. The tabulated calculation takes 1.51 times longer than the isothermal case. The rest comes mainly from Newton. The calculation involves 23% more assemblies than in the isothermal case. Each assembly also interpolates the thermal line at each port, and the response at each point (Colebrook friction, viscosity) is recalculated at each stage. Each full or half-step sequence retains its own factors. The tangent carries the stockage slope `(∂ρ/∂p)_T + (∂ρ/∂T)_p G κ`, where `G = (1 − e^(−Δt/τ)) τ/Δt` depends on elapsed time: `0,586 Δt` at the trapezoidal rule, `0,414 Δt` at the BDF stage. With a single factorization for the entire day, 10,020 assemblies were required. With `τ × 0`, the number drops to 6,673 assemblies and the trajectory matches the isothermal case bit by bit; with `τ × ∞` (`G = 1`), it reaches 6,741. A factorization per stage type brings the total to 8,216. It also reduces the daily balance error from −1.8·10⁻⁴ kg to 1.6·10⁻⁷ kg (1.2·10⁻⁵ kg in the isothermal case). This reading alone does not isolate the effect of `τ` variations throughout the day. [Benchmark D14](../validation/benchmarks/d14-full-networks/README.md) (`GAZFLOW_D14_PIPE_STORAGE`, `GAZFLOW_D14_RELAXATION=exact`)

**Limits.**

- Steel wall thermal capacity not represented in the coupled radial thermal model: the wall is held at `T_réf` (or at `T_sol` behind the global coefficient `U`). For a DN500 pipe of 10 mm steel at 70 bar, the wall (`ρ_acier c_acier e ≈ 37 kJ/(m²·K)`) stores approximately twice as much heat per m² as the gas (`ρ c_p D/4 ≈ 19 kJ/(m²·K)`). Between the minute (gas-wall exchange) and the hour (wall-soil exchange), the real gas thus retains a portion of its deviation, of the order of one third, which the model eliminates.
- Heat transfer correlations at ±30% approximately; `Pr` constant; free convection from a plate applied inside a horizontal cylinder, known at rest to within a factor of two; Chilton-Colburn analogy valid only outside the laminar regime. See sensitivity above and [limits](../limitations.md) regarding the effect of free convection on a day in a large network. In coupled thermal modeling, correlations are not used: heat transfer is that of the study's thermal model.
- Advection of `θ` neglected: the relaxation length (of the order of 170 D) must remain small compared to mesh cells; a very fine mesh behind a fast front is no longer valid in this case.
- `τ`, `κ` and `κ′` fixed on each stage: second-order in `Δp` along the isentrope, first-order in `Δt` for the dependence of `τ` on `θ`. With a linked table, for `|θ| ≤ 6 K`, response and correction are read along thermal lines (expansion around a line within 0.2 K, Hermite interpolation in temperature between two lines); beyond that, correction is expanded to second order in pressure, in `|Δp| ≤ 0,3 %` of `p⁰`, then evaluated in its exact form. The transition between paths (0.2 K between lines, 6 K, 0.3%) leaves a correction jump of the order of its error, below 10⁻⁸ of volumetric mass density.
- In coupled thermal modeling with a global coefficient `U`, gas exchanges only in `τ_U = ρ c_p D/(4U)`, of the order of 2.6 hours for a DN500 at 70 bar and `U ≈ 2 W/(m²·K)`: it retains the compression heat from hours, as in lot transport, where correlation film would transfer it to the wall in one minute. Only the radial model represents this wall.
- Breaks and critical flows outside the domain.

**Fixed origin isentrope.** The law `pipe_storage: isentropic` is the limit `τ = ∞` with fixed origin: at the first step, each point receives an origin `p_réf` (`pipe_isentropic_reference_pa_abs`) and follows the real gas isentrope passing through `(p_réf, T_réf)`, integrated in `ln p` by Runge-Kutta of order 4 (error of 5·10⁻¹³ in the ideal gas law between 70 and 40 bar, entropy GERG constant to within 10⁻⁶ J/(kg·K) at 20 near 120 bar). It never relaxes: a sustained pressure variation of `Δp` leaves an error of `(∂T/∂p)_s Δp`, i.e. 1.8 K per bar at 40 bar and 1.1 K per bar at 70 bar for methane. It remains a verification reference; thermal relaxation encompasses it. [Isentropic storage](../../../back/crates/gazflow-core/src/elements/pipe/isentropic.rs) · [Tests](../../../back/crates/gazflow-core/tests/transient_isentropic_storage.rs)

## Characteristic finite volumes on an isolated pipe

The [experimental module `characteristic_pipe`](../../../back/crates/gazflow-core/src/transient/characteristic_pipe.rs) studies wave propagation and an upstream closure in a horizontal pipe of constant cross-section, initially at rest at absolute pressure `p₀`. The downstream is an impermeable wall. The upstream imposes a piecewise linear pressure profile, and if requested, becomes an impermeable wall. The module does not handle node coupling, event detection, or time step selection. The [control `gazflow-pipe`](../validation/transient/ondes/suivi/commande.md) organizes time steps and closures. The [front tracking](../validation/transient/ondes/suivi/README.md) separately documents the numerical checks for the six cases R03 and the downstream physical limit breach. These tests do not qualify the implicit network solver.

### Model and units

For an ideal isothermal gas, we set `c² = Rₛ T`, `ρ = p/c²`, `A = πD²/4`, `Z = c/A`, and `p′ = p − p₀`. The mass flow rate `q` is positive toward the downstream. Here, `Z` is a resistance in Pa·s/kg, distinct from the gas compressibility factor. In the absence of convection and gravity, the equations are

```text
∂ₜp′ + (c²/A) ∂ₓq = 0
∂ₜq  + A ∂ₓp′     = −ν(q,ρ) q
ν(q,ρ) = g(q)/(2 D A ρ)
```

The Lee, Gonzalez and Eakin viscosity uses the molar mass of pure methane, irrespective of the specific heat constant provided for the equation of state. The Darcy core closure yields `g = 16πDμ` in laminar flow, `g = λ|q|` in turbulent flow, with a quintic interpolation between 2 000 and 4 000 in Reynolds number and `λ = [2 log₁₀(3,7 D/k)]⁻²` for roughness `k`. Efficiency is set to one. The frictionless option cancels the right-hand side term.

### Transport and closure

Each cell of width `Δx` stores the averages of the invariants `R = p′ + Zq` and `L = p′ − Zq`, transported respectively to `+c` and `−c`. For a time step of duration `h`, two relaxation steps of duration `τ = h/2` enclose the transport. At constant density, `qₘ = q exp(−τ ν(q,ρ)/2)` is predicted and then `q⁺ = q exp(−τ ν(qₘ,ρ))` is applied. The opposite corrections of `R` and `L` leave the average pressure unchanged, up to rounding.

In coordinate space based on cell widths, reconstruction is affine with minmod slope between neighbors, constant at both ends. At closure, a single front moves along the unfolded forward-backward path, modulo `2N`. If its internal position `w` satisfies `0 < w < 1` and the two successive differences `a, b` have the same strict sign, the mean cell `v` takes two constant values.

```text
J = signe(a) min(|a|/(1−w), |b|/w)
v_g = v − (1−w)J
v_d = v + wJ
```

Their weighted average is `v`, and each state remains between the average and its neighbor. At the wall, the opposite family provides the reflected neighbor.

At each face `j`, with `u = ch/Δx`, we integrate `R` over `[j−u,j]` and `L` over `[j,j+u]`. The wall extensions exchange the families. At imposed pressure, `R = 2 p′_amont − L` and the integral of the affine control are exact over the relevant portion of the step. The compensated cumulative sums of the averages and the integrals over the two possible cell portions yield a cost and memory of `O(N)` per step for transport, regardless of `u`. The search for the control segment is dichotomous.

### Balance and traces

Let `F⁺, F⁻` be these integrals and `K = A Δx/c²`. The signed transfer `Φⱼ = K (F⁺ⱼ − F⁻ⱼ)/2` is a mass in kg. The two adjacent cells share the same transfer. The evolution of each average satisfies

```text
Rᵢ⁺ = Rᵢ + F⁺ᵢ − F⁺ᵢ₊₁
Lᵢ⁺ = Lᵢ + F⁻ᵢ₊₁ − F⁻ᵢ
Mᵢ = K (p₀ + (Rᵢ + Lᵢ)/2)
ΔMᵢ = Φᵢ − Φᵢ₊₁
```

The published local balance is the maximum of the absolute values of the residuals of this last equality, including relaxations. The global balance is signed, `ΔM − Φ₀ + Φ_N`, with the inventory recalculated from the states. No inventory correction is applied.

Port pressures are absolute, in Pa. The incident traces at the end of the step come from reconstruction after the first relaxation. At a discontinuity, the left-hand time limit corresponds to the left-hand spatial limit at `u` for `L` and the right-hand spatial limit at `N−u` for `R`. The instantaneous upstream flow is `(p′_amont − L_incident)/Z` in kg/s. It is not used to calculate integrated transfers. The fields returned per cell by `fields()` are mean **gauge** pressure in Pa and mean flow in kg/s after both relaxations.

### Numerical domain and controls

The uniform mesh contains between 1 and 262,144 cells. Physical quantities must be finite and positive, with `0 < k < D`. The control command starts with `[0,p₀]` and includes at least one second time point strictly greater than the first. Time steps are strictly increasing. Each solvable step must verify `0 < u < N`. As long as the pipe is open, the caller must reach each control node without exceeding it and remain within the covered domain. To publish the open trace at the closure date, it completes the step at that date and then requests closure at the beginning of the next step. A re-opening is rejected.

The controls pertain to the average states and the computed traces at the end of transport. The two conditions `p₀ + R > 0` and `p₀ + L > 0` impose a positive pressure and subsonic flow. A step rejection preserves the last accepted state. These controls do not certify the extrema between two observations.

The module tests include among others the projection of a ramp, the forward-and-backward propagation of a pulse at integer Courant number, and traces on both sides of a shock. For relaxation alone in turbulent flow with constant density, the solution is `q(t) = q₀/(1 + λ|q₀| t/(2 D A ρ))`. With `D = 0,8 m`, `k = 10⁻⁵ m`, `ρ = 18,75 kg/m³`, and `q₀ = ±1 kg/s`, one obtains `q(20 s) = ±0,98904492956835765 kg/s`. The test verifies pressure and sign conservation, module decay, and error halving at least every doubling from 16 to 128 steps.

## Cell history and Newton tables in transient mode

In the [network solver](../../../back/crates/gazflow-core/src/assembly/system/transient.rs), the Newton starting point takes into account newly fixed pressures and scaling. The historical term uses absolute pressures in Pa from the previous state, collected during validation of pipe points with densities and flow rates. The BDF stage also validates the previous state on the grid and pressure groups of the current stage. Trapezoidal terms preserve cell ordering.

The [transient equations plan](../../../back/crates/gazflow-core/src/assembly/system/transient.rs) directly identifies continuity lines via an equation indicator. This includes internal pressures and outlet lines added after station commands. The report traverses lines in the same order and preserves normalizations, thresholds, and selection of the worst equation.

The two Newton evaluation tables are only reused when the entire assembly consists of active cells in the box and shares the same layout object. At equal dimension, an invalid reconstruction invalidates the tables. Branch C12 backups do not copy them. The [reuse tests](../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs) compare residuals, derivatives, and balances against calculations using fresh tables. Successive recordings are stored in the [campaigns D14](../validation/benchmarks/d14-full-networks/README.md).

For a homogeneous gas at fixed isothermal temperature, an evaluation with derivatives preserves densities, spatial term, cross-section, and inertia factor. The scalar residual requires the same mesh and bit-wise identity of the two pressures and two flow rates in SI units. It only reloads densities if both evaluations use isothermal linepack storage at both ports. With relaxation or isentropic flow, it recalculates densities using current stage laws. Reusing the spatial term with convection and the historical trapezoidal term also requires identical densities in both evaluations. Temporal terms, normalizations, and derivatives are recalculated. A local gas field, a new mesh, or a C12 restart triggers a fresh calculation. The [reuse measurement](../validation/benchmarks/d14-full-networks/reemploi.md) refers to the configuration at forced split stations.
