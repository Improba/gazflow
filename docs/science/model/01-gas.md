# Gas properties in the v2 kernel

## Composition and EOS selection

`Composition` contains the GERG molar fractions 21. The constructor requires molar fractions finite between 0 and 1 inclusive and a sum equal to 1 within `1e-12`. The tolerance covers floating-point rounding errors. The provided fractions remain unchanged. The molar mass is `M = Σ xᵢ Mᵢ`, in kg/mol, using the masses from NIST for GERG. [Composition and masses](../../../back/crates/gazflow-core/src/gas/composition.rs) [Source NIST](https://github.com/usnistgov/AGA8/blob/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C/GERG2008.cpp#L676-L696)

| Pre-tuning | Molar composition | Source |
|---|---|---|
| `methane_pur` | CH₄ pure, test gas G20 | [EN 437:2021, Table 2](https://preview.sist.si/sist-preview/71721/68e0f2380d46411aa7695c5c48b2e9f5/SIST-EN-437-2021.pdf#page=12) |
| `g25` | CH₄ 86 %, N₂ 14 %, test gas from family L | [EN 437:2021, Table 2](https://preview.sist.si/sist-preview/71721/68e0f2380d46411aa7695c5c48b2e9f5/SIST-EN-437-2021.pdf#page=14) |
| `gaz_h` | NIST1, example of a methane-rich gas with N₂, CO₂, ethane, propane, butanes, pentanes, and hexane | [GERG TM15, Table 8.1](https://www.gerg.eu/wp-content/uploads/2019/10/TM15.pdf#page=284) |
| `gaz_b` | GU1, example of a nitrogen-rich gas, containing CH₄, CO₂, ethane, propane, and butanes | [GERG TM15, Table 8.1](https://www.gerg.eu/wp-content/uploads/2019/10/TM15.pdf#page=284) |
| `h2_10`, `h2_20`, `h2_50`, `h2_100` | 10 %, 20 %, 50 % or 100 % H₂, remainder CH₄ | Test recipes L2 used in the NIST case |

NIST1 and GU1 illustrate their respective families. The actual compositions delivered depend on the network location and time period. The NIST1 pre-tuning explicitly divides the published parts by their total of 100.001 to account for table rounding.

`Gerg2008` is the reference choice across the entire composition range. The Rust port `aga8` computes the homogeneous state at given pressure and temperature. A density error is reported with an explicit status. The adapter applies the coordinate bounds of the extended range (60 to 700 K, absolute pressure positive up to 70 MPa). The published normal range is 90 to 450 K up to 35 MPa. `Gerg2008::range(p, T)` indicates whether a state falls within the normal range, where the published uncertainty of 0.1 % on volumetric mass applies, or only within the extended range. The numerical stability check does not replace flash calculation in the presence of multiple phases. [Kunz and Wagner, 2012](https://doi.org/10.1021/je300655b)

When the vapor-side search fails, `aga8` restarts the inversion at 3, 2.5, then 2 times the pseudo-critical density and may converge, without signaling, to a liquid root. The adapter therefore rejects with `EosError::LiquidLikeRoot` any root denser than the pseudo-critical point (`D_c = 1/Σ xᵢ/D_c,i`) at a temperature below `T_c = Σ xᵢ T_c,i` (Kay's rule, critical constants of pure substances from GERG). CO₂ at 280 K and 50 bar, or a gas rich in C₂⁺ at 220 K and 50 bar, are rejected. Supercritical dense states remain accepted: hydrogen gas at 100 bar and −10 °C, or at 150 bar and 220 K. This criterion is a guard, not a phase envelope calculation: above `T_c` pseudo-critical, a retrograde state of a heavy gas is not detected. [Guard Tests](../../../back/crates/gazflow-core/src/gas/eos/gerg.rs)

The values are returned in SI units of the model. The density `ρ` is in kg/m³, capacities and enthalpy in mass-based units, the Joule-Thomson coefficient in K/Pa, and the speed of sound in m/s. `Z` and the isentropic exponent are dimensionless. For the molar density `D` and molar mass `M`, the analytical derivatives at fixed composition come from the pressure derivatives of NIST. The following expressions assume that all quantities have already been converted to SI units.

```text
ρ          = M D
ρ_p|T      = M / p_D|T
ρ_T|p      = -M p_T|D / p_D|T
Z_p|T      = Z (1/p - ρ_p|T / ρ)
Z_T|p      = -Z (1/T + ρ_T|p / ρ)
```

The port `aga8` inverts pressure in logarithmic coordinates. Upon returning from inversion, `properties()` computes the pressure directly in kPa and returns it without modifying the requested pressure in `model.p`. The subtraction in logarithmic space loses precision for small pressure differences. The adapter therefore preserves the direct return `P₀` and refines the density using the available analytical slope, without additional thermodynamic evaluation.

```text
e = fma(−1000, P₀, p)    en Pa
Δρ = ρ_p|T e             en kg/m³
ρ = fma(D, M, Δρ)        avec D en mol/L et M en g/mol
```

Each operation `fma` rounds only once the product and the sum. If `|Δρ| > √ε × (D M)`, with ε the binary64 epsilon, the adapter preserves the initial product. This bounds the refinement amplitude near a poorly conditioned inversion. All other properties and density slopes remain evaluated by GERG at the initial root. The formula for the slopes of `Z` uses the published density. Validity checks, root selection, and balance thresholds remain unchanged. The [local decimal check](../validation/cases/gerg-nist-grid/README.md#inversion-accuracy) pertains to numerical precision in homogeneous gas. It does not guarantee monotonicity between consecutive floating-point pressures.

### Reuse a direct evaluation

During the [transient integration](../../../back/crates/gazflow-study/src/transient.rs) with GERG direct, isothermal, and no composition transport, each calculation has a [4 096 states cache](../../../back/crates/gazflow-study/src/gerg_cache.rs). The 21 molar fractions must be bit-for-bit identical to those of the study gas. Any other composition directly invokes the equation of state. The key associates the bits of the absolute pressure in Pa and the temperature in K. Two consecutive floating-point pressures remain distinct.

A success restores all properties and their derivatives. An inversion error never enters the cache. When the cache is full, the entry oldest by insertion date is removed first. Two simultaneous calculations can solve the same state, but they insert it only once. The cache disappears at the end of the integration. The initial state, interpolated tables, thermal coupling, and transported mixtures preserve their computation paths. The published mode remains `direct` since all states originate from the same inversion without interpolation. [Measurements on network 582](../validation/planning/cache42/README.md).

### Comparison with NIST

The [V2 mesh NIST](../validation/cases/gerg-nist-grid/README.md) covers 294 states from 1 to 250 bar and from 250 to 350 K. It compares ten values and derivatives against the C++ NIST at `1e-6` relative. The [HEOS reconciliation](../validation/cases/gerg-nist-grid/recoupement-heos.md) preserves model discrepancies and HEOS flash failures. The mesh qualification refers to the homogeneous branch calculated by GERG. [GERG adapter](../../../back/crates/gazflow-core/src/gas/eos/gerg.rs)

The [control of wave speed and expansion](../validation/cases/gerg-nist-grid/README.md#speed-of-sound-and-constant-enthalpy-expansion) uses density and temperature slopes obtained through enthalpy-fixed inversion. The 294 states satisfy the four internal controls. The [experimental expansion bench for H₂](../validation/h2-binary-thermophysics/detente-h2/README.md) separately compares the Joule-Thomson coefficient of GERG against measurements.

The [CH₄/H₂ bench](../validation/h2-binary-thermophysics/README.md) distinguishes between implementation consistency of GERG and comparison against measurements. GERG deviations exceed the published uncertainty for 62 of the 391 volumetric densities and seven of the nine adiabatic wave speeds. The [verification of pure H₂ and gaseous CO₂](../validation/special-gas/e03/README.md) pertains to pure substances. It does not cover intermediate compositions between the last measured mixture, close to 50 % molar H₂, and pure H₂.

`IdealGas` uses `Z = 1`, `ρ = p/(RₛT)`, `h = cₚT` and `cᵥ = cₚ − Rₛ`. The caller provides `cₚ`. The constant `Rₛ` equals `R/M` unless specified otherwise for the reference fluid with `with_specific_gas_constant`. `PseudoCritical` takes as input `p_c`, `T_c`, `M`, and an ideal capacity. The provided molar mass determines `Rₛ = R/M` independently of previous fractions used in evaluation. `PseudoCriticalForm::max_pressure_pa` gives the maximum declared pressure for natural gas by Steinbach (2015, §10.1.1): 70 bar for AGA linear, 150 bar for Papay. Neither the evaluation nor the result respects this, and no reduced temperature bound is published. These correlations are not qualified for hydrogen-rich gases: for pure H₂ at 70 bar and 283.15 K, Papay gives `Z = 1,000001` versus 1.0430 for GERG. By setting `π = p/p_c` and `θ = T/T_c`, both correlations can be written

```text
Papay          Z = 1 − 3,52 π 10^(−0,9813 θ) + 0,274 π² 10^(−0,8157 θ)
AGA linéaire   Z = 1 + (0,257 − 0,533/θ) π
```

The pseudo-critical model obtains the enthalpy correction by integrating `(∂h/∂p)ₜ = v - T (∂v/∂T)ₚ` from zero pressure. This choice provides a calorically consistent approximation with `Z(p,T)` for literature comparisons. [EOS and differential controls](../../../back/crates/gazflow-core/src/gas/eos/reduced.rs) [Comparisons with GasLib, Steinbach](https://www.ifam.uni-hannover.de/fileadmin/ifam/ordner/steinbach/publications/final/MO-21-Chapter-10.pdf#page=3)

## Tables and derivatives

The cache builds immutable tables for an EOS instance and a mesh specification. Isotermically, the interpolant is a cubic spline in pressure. With thermal variation, it is the tensor product of cubic splines in pressure and temperature. The slopes at endpoints follow the five-point unilateral differentiation formula. Internal joints are C² continuous. Outside the range, each axis extends its tangent with C¹ joins. The derivatives of the isothermal table pertain to pressure. A steady state or transient solution may use this extension if properties remain valid. When pressures exit the table range, the detailed result publishes a warning named by node, and by pipe for its boundaries and cell average pressures, indicating that the tangent continuation has been used (the table range is then no longer guaranteed by its calibration). [Fornberg, 1988](https://doi.org/10.1090/S0025-5718-1988-0935077-0)

In the `CompositionTable` two- or three-source regime, Bernstein polynomials expressed on the simplex of fractions interpolate the spline coefficients. The compositions at nodes are real mixtures of the sources. Derivation uses the fractions of sources 1 and 2, with source 0 carrying the balance in the ternary case. In the binary case, only the fraction of source 1 is independent. A demand involving more than three sources selects direct evaluation before solving. If a local composition cannot be decomposed over the sources and if those are affinely dependent (two sources coincident, or a third source mixing the other two), rejection explicitly states this instead of announcing a composition outside the simplex. `GasTable::evaluation` provides the value `EosEvaluation` transmitted to `ModelStamp`. The derivatives and Hessians of `Z` and `ρ` exactly compute the derivatives of the interpolant, including mixed terms. [Implementation](../../../back/crates/gazflow-core/src/gas/table.rs)

The table interpolates separately `ρ` and `Z`. In the [pipe residual](02-pipe.md), the momentum quantity coefficient equals `χ = p_m/ρ(p_m)`. Replacing it with `Z(p_m) Rₛ T` would introduce the discrepancy between these two interpolants. For the inventory, each half-volume receives the density at the pressure of its port. The [TransHyDE comparison](../validation/transhyde/README.md) applies GERG and Papay to these terminal states for pure H₂. The [inventory calculation](../../../back/crates/gazflow-core/examples/transhyde_stock.rs) distinguishes the temperatures provided at the two ports from the uniform case at 283.15 K.

Independent fine-grid checks achieve `1e-6` relative on `Z`. For the CH₄-H₂-N₂ simplex, degree 10 failed at 72.5 bar with `1,96e-6` relative error. Degree 14, tested with the same threshold, satisfies this reference grid. A grid or a different composition must verify the error on its own domain. Tests compare the returned derivatives against finite differences from the table and check connections. [Three-regime test](../../../back/crates/gazflow-core/tests/gas_tables.rs)

### Pipe evaluation at fixed temperature and composition

For an isothermal table with a single source, `IsothermalGas::with_table` validates temperature, fractions, and composition, then preserves an immutable view of pressure coefficients. At each point, density calculation traverses the four pressure coefficients in the order defined by the existing spline, including tangent extension. The Courant condition and cell Jacobian require a first derivative. A single interpolation then provides both density and its pressure derivative. This derivative is subsequently applied to the unknown derivatives within the cell. Second-derivative requests preserve the general calculation scheme.

For scalar diagnostics, the eight properties and their validity controls are preserved. The Lee, Gonzalez, and Eakin coefficients-dependent solely on temperature and molecular weight-are prepared using this view. Viscosity is evaluated at each density. A prescribed viscosity takes precedence, and compositions containing hydrogen preserve either the Lennard-Jones law or the transition described below. No previously computed value at a prior pressure is reused.

[Comparison tests](../../../back/crates/gazflow-core/src/elements/pipe/prepared_tests.rs) compare the two paths on the 135 grid, between its nodes, beyond its boundaries, and in both flow directions. They also control rejections, table changes, Courant limits, and the four derivatives of the two cell residuals. The full-day impact is measured separately in the [paired campaigns D14](../validation/benchmarks/d14-full-networks/README.md). The [temporal benchmark B13](../validation/transient/b13/README.md) compares estimators and time steps for a given mesh.

## Evaluation cost

The timings in this section isolate calls to the EOS. The Criterion benchmark uses Rust 1.88 in Docker on an Intel Core Ultra 7 155H (x86-64). Direct GERG evaluation is timed at 70 bar absolute and 288.15 K. Tables are built before timing. Tabulated calls cover 64 points between 2 and 238.25 bar and, for thermal calculations, between 261.25 and 340 K, with varying CH₄, H₂ and N₂ fractions for the simplex. The full call returns the state and the first and second derivatives of Z and ρ.

The isothermal path from a source varies only in pressure. The bicubic method combines 16 spline coefficients per property. Cubic weights and their derivatives are contracted along both axes. The differential test verifies the six components using a dual of order 2 at boundaries, between nodes, and in extension.

The simplex kernel preserves the adjusted Bernstein polynomial. Weights are constructed using divided powers divided by factorials, with part of them factoring by row. Differences in coefficients yield analytical derivatives at lower degrees. For the ternary simplex of degree 14, each pressure control contracts 120 terms for Z, twice 105 terms for the composition gradient, and three times 91 terms for its Hessian. Weights are shared among the four pressure controls. The contraction thus covers 2,412 products per isothermal point and per hydraulic property. Controls are grouped into overlapping tiles of seven values for four cells. The ternary benchmark conserves approximately 3.09 million coefficients thus prepared, compared to 0.90 million before optimization.

Comparisons with the original Dual2 calculation cover two and three sources, interior, faces, vertices, and pressure and temperature extensions. They verify mixed derivatives and all tabulated values.

| Tabulated regime | Z only | Z, gradient, and Hessian | Complete state, gradient, and Hessian of Z and ρ |
|---|---:|---:|---:|
| Pressure, single source | 0.029 µs | 0.111 µs [0.109 to 0.112] | 0.152 µs |
| Pressure-temperature, single source | 0.056 µs | 0.088 µs [0.086 to 0.091] | 0.234 µs |
| Ternary isothermal Bernstein, variable fractions | 0.536 µs | 1.236 µs [1.178 to 1.307] | 4.137 µs |
| Local ternary isothermal spline CH₄/H₂/N₂, variable fractions | 0.049 µs | 0.130 µs [0.122 to 0.137] | 0.300 µs |
| Local binary isothermal spline gas H/H₂, variable fractions | 0.031 µs | 0.058 µs [0.058 to 0.058] | 0.109 µs |
| Local ternary isothermal spline gas H/H₂/gas B, variable fractions | 0.054 µs | 0.123 µs [0.122 to 0.124] | 0.312 µs |

At 1, 5 and 21, non-zero components, the direct full call costs respectively 1.585, 5.364 and 14.302 µs. The durations are central estimates from Criterion, with a confidence interval of 95% for the column targeted by the budget. The target of 0.2 µs is achieved solely in pressure, using bicubic interpolation, and for each of the three local configurations measured. The local measurements use the same fast core at 288.15 K. Two independent measurements place the bicubic method at 0.096 and 0.088 µs after direct derivation of tensor weights, versus 0.436 µs using duals. For the Bernstein simplex, the time with derivatives decreases from 15.445 to 1.236 µs, representing a speedup factor of 12.5. This regime remains 6.2 times above the D14 budget. A separate measurement on the same 64 points estimates base construction at approximately 0.61 µ-seconds and property contraction with preconstructed bases at approximately 0.83 µs. These lot medians do not add up to the Criterion time. Contraction remains the most costly phase in this measurement, followed by base construction. The single-source calculation remains on its dedicated kernels. [Benchmark Criterion](../../../back/crates/gazflow-core/benches/gas_eos.rs)

## Local spline prototype for an isothermal ternary system

The prototype evaluates Z on 64 spline control points of a cubic tensorial spline in pressure and two independent fractions. All GERG nodes are within the CH₄/H₂/N₂ triangle. The phantom values from the rectangle arise from a quartic continuation via finite differences over five physical nodes along a chord. Shared controls provide C² continuity between cells. The pressure extension uses tangents at both endpoints (C¹).

On the same 64 variable points at 288.15 K, with fraction verification, indexing, and gradient and Hessian computation, Criterion measures **0.135 µs** [0.127 to 0.143] for 64×64 composition cells and 120 pressure cells ranging from 1 to 250 bar. At this mesh, base construction costs 0.705 to 0.824 s across the four tested temperatures and uses 259,545 physical GERG calls. The Z coefficients occupy 4,417,176 bytes.

| Temperature (K) | Maximum relative error of Z against GERG at 64×64 |
|---:|---:|
| 250 | 8.303 × 10⁻⁷ |
| 288.15 | 6.144 × 10⁻⁷ |
| 300 | 5.249 × 10⁻⁷ |
| 350 | 3.054 × 10⁻⁷ |

Each isotherm comprises 27,541 sondes, with two points per composition cell, including faces, vertices, and internal edges of faces. The 48 × 48 mesh exceeds 10⁻⁶ at 250 and 288.15 K on intra-cell sondes. At 64 × 64, gradients and Hessians agree with finite differences of the interpolant, up to faces and vertices along physical directions. Mixed comparisons against GERG differences, junctions, and tangent extensions are reproducible by the example. The error bound is observed on these sondes and these four isotherms. This prototype treats Z for the indicated ternary.

In the Cargo container, the benchmark `cargo bench -p gazflow-core --bench simplex_local` and the example `cargo run --release -p gazflow-core --example simplex_local_validation -- 250 32 48 64` reproduce the protocol. [Benchmark of the prototype](../../../back/crates/gazflow-core/benches/simplex_local.rs) · [Calibration example](../../../back/crates/gazflow-core/examples/simplex_local_validation.rs)

## Local spline in production

The local GERG table accepts two or three ordered recipes at fixed temperature. `GasTable::build_local_isothermal` directly constructs the table, while `GasTableCache<Gerg2008>::get_or_build_local_isothermal` reuses a table when the recipes, their order, and the exact temperature match. The shortcuts `build_local_ternary_isothermal` and `get_or_build_local_ternary_isothermal` fix the recipes (CH₄, H₂, N₂) in this order. Each table covers 120 pressure cells ranging from 1 to 250 bar absolute and an isotherm from 250 to 350 K inclusive. `local_fraction_cells()` specifies the resolution of 64 cells per axis for the reference ternary, and of 96 cells per axis for the other local recipes.

`GasTableCache<Gerg2008>::for_gerg_study` selects the operating mode prior to calculation. A source uses a pressure table or a bicubic spline if thermal modeling is active. Two or three sources default to the local isothermal spline and the Bernstein simplex in thermal modeling. From four sources, the default choice is GERG direct. The operating mode is passed to `ModelStamp` by the caller who prepares the study. These defaults apply to this selector. The studies [steady-state](../../../back/crates/gazflow-study/src/steady.rs) and [transient](../../../back/crates/gazflow-study/src/transient.rs) of `gazflow-study` require `EosEvaluation::Direct`. A [pre-tuning](../../../back/crates/gazflow-study/src/config.rs) sets GERG-2008 and 288.15 K.

The selector also accepts a compatible requested mode, either GERG direct or Bernstein for two or three sources. A local calibration failure is reported back to the caller and creates no cache entry. A different mode is then explicitly chosen before solving.

Outside the reference ternary, the composition axis uses the coordinate `u = x + x(1 − x)(1 − 2x)`. The symmetric transformation preserves the triangular domain. It refines near the edges, with a strictly positive derivative. The derivatives are transformed to physical fractions via the chain rule, including mixed terms. For general ternary recipes, the local continuation combines two quartic extrapolations when their chords have five physical nodes. The weight of a chord increases with the available length toward the interior. This weighting avoids a sharp directional change in the middle of a face. All GERG construction and validation calls remain within the simplex of physical recipes.

Before issuing a local table, the constructor verifies that the eight interpolated fields form a valid state and compares Z to GERG at mesh-independent points. Probes cover each pressure cell at representative compositions, each composition cell at seven pressures, faces and their neighborhoods for the ternary. `local_validation()` provides the number of probes and the largest relative error of Z observed. The rejection threshold is 10⁻⁶ on Z. The diagnosis indicates the absolute pressure and applied fractions, as well as the error or failure pattern. Calibration qualifies only the sampled recipe and isotherm and does not bound the error between all probes. This homogeneous calculation does not perform any liquid-vapor flashing.

| Ordered recipes | Probes per isotherm | Maximum relative error of Z, calibration | Independent mesh |
|---|---:|---:|---:|
| Gas H, H₂ | 1 944 | 4.75 × 10⁻⁷ | 5.40 × 10⁻⁸ |
| Gas H, H₂, gas B | 68 412 | 4.87 × 10⁻⁷ | 5.44 × 10⁻⁸ |

The maxima pertain to tests at 250, 288.15, and 350 K. Pressure and composition gradients, as well as all terms of the interpolant's Hessian, have also been recovered via finite differences. The CO₂/H₂ case at 250 K is rejected with a relative error of 1.014 × 10⁻⁶ at 10.3375 bar absolute at the pure CO₂ vertex. It is also rejected at 288.15 K and passes the probes at 350 K. These measurements describe the outcome of the homogeneous model calibration and do not determine the mixture phase.

The construction and calibration together take approximately 0.16 to 0.17 s for H/H₂ gases and 7.24 to 8.00 s for H/H₂/gas B in the above tests. When run at a fixed temperature of 288.15 K, construction with calibration takes 0.654 s for CH₄/H₂/N₂, 0.091 s for H/H₂, and 4.204 s for H/H₂/gas B. The recovery of a `Arc` in cache takes respectively 28.45 ns, 20.62 ns, and 34.40 ns in this benchmark. The eight fields occupy 779,328 bytes for H/H₂ and 77,153,472 bytes for H/H₂/gas B in resident coefficient form. The main working tables of the general ternary occupy up to 152,748,288 bytes simultaneously during adjustment. The reference ternary retains 35,337,408 bytes of coefficients. Each cache stores a table per ordered recipe set and effectively constructed temperature.

The full call returns the eight `EosValues` quantities and the analytical derivatives in pressure and composition of the same splines of Z and ρ. The functions `compressibility`, `compressibility_with_derivatives`, and `evaluate` share the same coefficients for Z. The example `cargo run --release -p gazflow-core --example local_source_validation` reproduces comparisons for the new recipes. The example `simplex_local_validation -- --api 250 262.381 277.419 288.15 300 315.173 337.641 350` probes the reference ternary on 27,541 states per isotherm. Its worst relative error of Z against GERG is 8.406 × 10⁻⁷ at 262.381 K. [API](../../../back/crates/gazflow-core/src/gas/table.rs) · [Public Benchmark](../../../back/crates/gazflow-core/benches/gas_eos.rs) · [Example of New Recipes](../../../back/crates/gazflow-core/examples/local_source_validation.rs) · [Example of Reference Ternary](../../../back/crates/gazflow-core/examples/simplex_local_validation.rs)

## Local thermal tables with multiple sources

The Bernstein thermal path has been remeasured with 64 points varying simultaneously pressure, temperature, and mole fractions. The binary CH₄/H₂ takes 1.659 µs [1.567 to 1.736] for Z, its gradient, and its Hessian. The ternary CH₄/H₂/N₂ takes 4.883 µs [4.768 to 5.003]. The previous measurement of 1.236 µs referred to an isothermal simplex ternary.

| Thermal regime, 64 variable points | Z only | Z, gradient, and Hessian | Complete state and derivatives of Z and ρ |
|---|---:|---:|---:|
| Binary Bernstein polynomial of degree 14 | 0.787 µs | 1.659 µs [1.567 to 1.736] | 3.817 µs |
| Ternary Bernstein polynomial of degree 14 | 1.035 µs | 4.883 µs [4.768 to 5.003] | 21.708 µs |
| Binary local thermal spline | 0.191 µs | 0.304 µs [0.280 to 0.333] | 0.820 µs |
| Ternary local thermal spline | 0.237 µs | 0.836 µs [0.817 to 0.860] | 2.858 µs |

The two public local captures, pinned to a fast core of Core Ultra 7 155H, yielded 0.151 then 0.304 µs in binary and 0.583 then 0.836 µs in ternary for Z and its derivatives. The binary passed 0.2 µs on the first run. Repetition does not confirm this target and ternary exceeds it in both cases. The public benchmark recalculates the stencil on each call and the 64 points vary across all active axes.

The ternary diagnostic benchmark of the retained kernel, with the same axis fingerprint and synthetic coefficients, yields 1.123 µs in scalar and 0.368 µs in SIMD with stencil recalculation. Providing precomputed indices and weights reduces the time to 0.307 µs on this run. These measurements isolate the contraction. They do not validate the public target. Each ternary stencil reads 256 f64 coefficients (2 KiB), performs 328 vector accumulations, and concludes with 15 scalar products in pressure to form the gradient and Hessian. The experimental fusion of indexing and weights within the SIMD dispatch was abandoned after the public time regressed. [Ternary Diagnostic Benchmark](../../../back/crates/gazflow-core/benches/thermal_local.rs)

### Profiling and memory layout tests

The gperftools profile of the public path `compressibility_with_derivatives` recorded 7,979 samples during Criterion collection, after table construction and warm-up. The AVX kernel accounts for 62.1% of the samples. Construction of the stencil and its weights accounts for 19.9% of the samples, of which 11.8% is attributed to `axis_stencil`. The previous profile of the preindexed microbenchmark counted 93.2% of the 1,204 samples in the AVX contraction. Disassembled, the contraction body contains 32 control flow jumps and 121 instructions accessing the stack with a YMM register.

Three prototypes preserved the spline coefficients, the analytical derivative order, and domain controls. The measurements below are central estimates in µs, on the Core Ultra 7 155H, with Docker and Rust 1.88 in release. The public benchmark traverses the same 64 states and executes the three real calls. Each measurement includes 24 samples and 2 seconds of collection, on logical CPU core 20 except for the bounds prototype on CPU core 21. The executions experienced variations in frequency and load. The calibration cost of the same table varied from 46 to 92 seconds across these runs. The reference table remains unchanged.

| Variant | Z only | Z, gradient, and Hessian | Full state | Coefficient bytes |
|---|---:|---:|---:|---:|
| Reference, two replays | 0.460 / 0.553 | 0.874 / 0.898 | 3.931 / 4.644 | 658 791 936 |
| Decomposed contraction by composition plane | 0.531 | 0.844 | 6.321 | 658 791 936 |
| Range checks once per AVX plane | 0.443 | 0.794 | 5.854 | 658 791 936 |
| Pressure and temperature panels for Z | 0.286 | 0.634 | 3.651 | 723 733 824 |

The tiling isolates the linepacks from the Hessian of internal loops. The plane-based control checks the maximum scope of a four-coefficient load before contraction. The pre-indexed comparisons of these two variants cover the reference case dispersion, while the full state call is more costly in public captures. The tiling groups pressure and temperature controls into panels of eight cells with a three-control halo. On the same executable and same synthetic series, it yields 0.442 µs with indexing and 0.306 µs after indexing, versus 0.413 and 0.308 µs with the current layout. The synthetic results are bit-for-bit identical. The tiling adds 64,941,888 bytes to the real table. In all four cases, calibration on 170,650 probes yields the same relative maximum of Z, 8.303 × 10⁻⁷. No prototype achieves the 0.2 µs target or a reproducible gain justifying its cost or complexity. [Benchmark public](../../../back/crates/gazflow-core/benches/gas_eos.rs) · [Contraction benchmark](../../../back/crates/gazflow-core/benches/thermal_local.rs)

`GasTable::build_local_thermal` and `GasTableCache<Gerg2008>::get_or_build_local_thermal` explicitly request the local thermal spline and a temperature grid. The pre-study selection accepts the serialized regimes `local_binary_thermal_table` and `local_ternary_thermal_table`. The cache identity includes ordered receipts and the exact temperature axis. If the adjustment fails or if GERG fails at a probe, the error identifies pressure, temperature, and fractions. Historical thermal regimes preserve their interpolants.

The construction assembles isothermal slices between 1 and 250 bar absolute, then adjusts splines along temperature. The requested temperature axis must remain between 250 and 350 K with at most 51 nodes. Stored composition controls follow the simplex with the three-control halo required for stencils. GERG is evaluated only within the physical simplex. Splines have C² interior continuity and tangential C¹ continuation at pressure and temperature boundaries. The AVX2/FMA contraction and its scalar equivalent evaluate the same interpolant. The full state returns the eight quantities of `EosValues` and the derivatives of the same Z and ρ splines.

On T-shaped cross-sections at fixed pressure and composition, 21 cubic nodes yield temperature differences up to 7.021 × 10⁻⁷ for CH₄/H₂/N₂ and 1.084 × 10⁻⁶ for gas H/H₂/gas B. With 31 nodes, these maxima on the same cross-sections are 1.196 × 10⁻⁷ and 1.475 × 10⁻⁷, respectively. A global Chebyshev interpolation with 9 nodes results in differences up to 3.811 × 10⁻⁶ and 5.368 × 10⁻⁶ on these cross-sections. With 13 nodes, the differences are 7.638 × 10⁻⁸ and 1.525 × 10⁻⁷. The local spline maintains four active temperature controls and preserves cell-to-cell connections. [Isolated temperature error measurement](../../../back/crates/gazflow-core/examples/thermal_accuracy_budget.rs)

The build-time calibration tests the domain of each table and rejects any relative error Z greater than or equal to 10⁻⁶. At 31 nodes between 250 and 350 K, it yields 4.769 × 10⁻⁷ on 11,460 probes for CH₄/H₂ and 8.303 × 10⁻⁷ on 170,650 probes for CH₄/H₂/N₂. The ternary is also cross-validated on an independent GERG grid, with a maximum error of 2.417 × 10⁻⁷. The gradient, mixed terms, C² continuity, and C¹ continuity are verified separately. The bounds are established for the probes, acceptance tests, and grids indicated. [Example of off-mesh validation](../../../back/crates/gazflow-core/examples/verify_thermal_local.rs) · [Thermal integration test](../../../back/crates/gazflow-core/tests/local_thermal_table.rs)

The memory footprint of the coefficients for the eight fields amounts to 25,717,824 bytes for CH₄/H₂ and 658,791,936 bytes for CH₄/H₂/N₂. The construction memory limit is set at 2 GiB of resident coefficients per table. For a ternary with refined composition axis, 31 temperature nodes require 1,386,164,736 bytes of coefficients. With 51 nodes, this exceeds the memory limit and the constructor rejects it. During construction, an isothermal slice and its intermediates are added to the already allocated coefficients. The cache retains one instance per axis and per effectively constructed recipe set. The construction with calibration takes between 0.85 and 1.37 seconds for the binary and between 39.40 and 48.65 seconds for the ternary in both measured cases. The cost of a hot call and the cost of construction are distinct measures. [Benchmark of public calls](../../../back/crates/gazflow-core/benches/gas_eos.rs)

## Transport and thermal baselines

For natural gas without H₂, viscosity follows the Lee, Gonzalez and Eakin correlation with density calculated at current state. Starting from 1 mol% H₂ (`HYDROGEN_TRANSITION_FRACTION`), it follows the dense fluid Lennard–Jones model with Lorentz–Berthelot rules. Between 0 and 1%, `HydrogenTransition` linearly blends the two models: `μ = (1 − w) μ_LGE + w μ_LJ`, with `w = x_H₂ / 0,01` and LGE evaluated using the mixture molar mass. The two correlations differ by −6.2% (methane, 70 bar, 288.15 K), −7.5% (methane, 1 bar) and −4.7% (test gas, 70 bar); without this transition, even trace amounts of H₂ generated by numerical diffusion of a front would cause a significant jump in viscosity. The width of 1% is a numerical convention, not an adjusted parameter. The Owuna validation mixtures (10% H₂ and above) are beyond this range and their results remain unchanged. For variable composition, [each local gas](../../../back/crates/gazflow-core/src/transient/quality.rs) uses its own composition at the moment when `IsothermalGas::new` builds it. The [transport law](../../../back/crates/gazflow-core/src/gas/transport.rs) can therefore vary from one parcel to another.

The Lennard–Jones parameters cover the 21 GERG species:

| Species | Source of parameters (ε/k, σ) |
|---|---|
| CH₄, N₂, CO₂, C₂H₆, C₃H₈, i/n-C₄, i/n-C₅, n-C₆, H₂, Ar | Owuna et al. (2025), Table 6 |
| He, O₂, CO, H₂O, H₂S | Svehla (1962), NASA TR R-132, Table I(a), adjusted to viscosity (He: methods 2 and 22 in the report) |
| n-C₇ to n-C₁₀ | Chung et al. (1988) relations, `ε/k = T_c/1,2593`, `σ = 0,809 V_c^(1/3)` (Å, cm³/mol), with critical constants from GERG-2008 |

These species are present only in trace amounts in a network gas. The water parameters, polar, are those of a Lennard–Jones potential adjusted to vapor viscosity. No mixture measurement containing these species validates the law. [Lee, Gonzalez and Eakin, 1966](https://doi.org/10.2118/1340-PA) [Galliéro et al., 2005](https://doi.org/10.1021/ie050154t) [Dense parameters and formulation, Owuna et al., 2025](https://doi.org/10.1021/acs.jced.5c00401) [Svehla, 1962](https://ntrs.nasa.gov/citations/19630012982) [Chung et al., 1988](https://doi.org/10.1021/ie00076a024)

Independent comparison on 15 methane and dry H₂/CH₄ mixture measurements yields a maximum deviation of 4.04% at retained points. Measurement uncertainties and correlation spreads set the threshold for each comparison. [Case V2 viscosity](../validation/cases/viscosity-owuna/README.md)

The thermal properties follow ISO 6976:2016. Combustion temperature and metering volume conditions are independent. Molar and mass bases are accessible independently of volume correction domains. The energy flow rate calculation preserves the volume reference used by the PCS or PCI. The three acceptance tests in Annex D use the ISO reference corresponding to each pair of temperatures. [ISO 6976 Calculation and Reference Conditions](calorific-iso6976.md)
