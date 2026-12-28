# Scientific and technical re-evaluation of December 24, 2026

Re-read of commit `678d500` from `main`, by domain: thermophysical properties of gas, steady-state operation, transient operation, stations and nomenclature, estimation and studies, server and continuous integration. Each finding was independently recalculated before being accepted. This page presents what was verified, what was corrected, how the corrections affect results, and what remains open. The [audit of version 0.2.0](audit-2026-12.md) remains the reference for findings `A-…`.

## 1. What was independently recalculated and found correct

| Domain | Independent checks |
|---|---|
| Pipe | Integrated form p₁² − eˢ·p₂² with equivalent length and elevation sign, re-derivative and numerically integrated; case `v1_incline` recovered bit by bit; average pressure at ⅔; acceleration term. |
| Friction | Colebrook solved in five Newton steps converging to 9·10⁻¹⁶ for Re between 2·10³ and 3·10⁸; Hofer; laminar and connected at C² with zero flow. |
| Steady-state solver | Signs of nodal balances, Jacobian via dual numbers consistent with residual, Armijo line search, complementarity of valves and regulators. |
| Thermal steady state | Exponential profile, heat exchanged, energy closure via secant cp, mixing at nodes. |
| Gas | GERG-2008 adapter (units, derivatives, Joule-Thomson, speed of sound, κ); ISO 6976:2016 (recomputed methane PCS: 37.779 MJ/m³ in 15/15 and 39.828 MJ/m³ in 25/0); molar balances for mixtures; reference conditions; automatic differentiation; hydrate diagnostics. |
| Transient | Conservative continuity; momentum in p² with gravity via integrating factor; TR-BDF2 coefficients and embedded estimator; inverse CFL lower bound; mass balance closed to 5·10⁻¹² kg over 6.8·10⁴ kg via independent reimplementation; tank discharge; open tube. |
| Stations | Isentropic height within 0.2% of exact GERG compression; turbo chart and margins; piston; drives; mass balance with fuel; derivatives of NLP; no stronger assertion of optimality or infeasibility than what the code demonstrates. |
| Studies | Propagation of uncertainty in pipe D02; mesh; energy accounting E04; forecast D03 without leak between selection and reserved period, correct metrics; surveillance bounds. |
| Server | Reading archives, traversal of an impossible path, constant-time authentication, asynchronous computations outside runtime, no panic on user input in `server` and `io`. |

## 2. Corrections and their impact on results

### 2.1 Corrections that alter a computed result

| Topic | Before | After | Effect |
|---|---|---|---|
| Station discharge temperature | Closed-form expression T₂ = T₁[1 + (rₑ − 1)/η], valid only for ideal gas | Enthalpy balance h(p₂,T₂) = h₁ + H/η with EOS | −2.8 to −4.7 K in real gas between 30 and 85 bar. 50 → 70 bar, 15 °C, η = 0.80: 319.95 K → 317.15 K (exact GERG 317.17 K). GasLib-11 methane point: 322.662 K → 322.069 K. Height, power, and fuel unchanged. Affects thermal studies with operating stations and multi-stage stations in real gas. [Stations](model/04-stations.md) |
| Valve Cv | Ratio cp/cv of real gas | Isentropic exponent κ = ρc²/p | Methane at 70 bar and 15 °C: cp/cv = 1.584, κ = 1.402, previously overestimated choked flow by 6.3%. At 85 bar and 15 °C, or 70 bar and 0 °C, the calculation exited the CEI domain and failed; it now converges. Ideal gas unchanged at the bit level. [Valve Cv](model/03-cv.md) |
| Viscosity with hydrogen | Switching of law upon the first trace of H₂ (jump from −4.7 to −7.5 %); rejection of gases containing He, O₂, CO, H₂O, H₂S, C₇ to C₁₀. | Linear interpolation between 0 and 1 % of H₂; the 21 species accepted. | The 15 validation points remain unchanged (maximum deviation 4.04%). Only gases with less than 1% H₂ change: at most 1.5% Δp in smooth pipe, negligible in rough regime. [Gases](model/01-gas.md) |
| D02 estimator window | Weighted mean square of residuals Σwr²/Σw, excluding the two coefficients of the regression line | Factor n/(n − 2) | Only the half-widths of the window change, by replay. Acceptance tests R12 and mesh: +0.5 to +0.7 % (R12: 2 720.805 → 2 739.846 Pa; periodic profile: 2 707.374 → 2 723.144 Pa; five reserves: +0.53 to +0.78 %; mesh: 1 305.965 → 1 312.604 Pa on average). Dynamic series D02: +0.8 % median per frame, up to +8.4 % per frame; seven frames receive `wide_interval`. Errors, rejections, coverage, and verdicts remain unchanged. [Estimation](model/12-offline-estimation.md) |

No `validation/cases` case contains a station or a Cv valve. Published station studies use an ideal gas and remain unchanged. GasLib-11 demonstrations are isothermal at one stage, and GasLib-4197 days have stations either shut down or in bypass: this correction does not alter their results. The thermal relaxation storage, now default for pipelines since December 24, does change this ([pipeline storage](model/02-pipe.md#thermal-relaxation-storage)).

### 2.1 bis: Option added without altering the default calculation

| Topic | Before | After | Effect |
|---|---|---|---|
| T1, speed of fast transients | Isothermal storage only: speed c_T, including with coupled thermodynamics (shifted by one time step) | Option `model_options.pipe_storage: isentropic`: each pipeline storage point stores on the GERG isentrope of its initial state; speed c_s; inverse CFL floor and default mesh follow c_s; rejected with `thermal` | Default identical to bit level (option omitted from stamp; test sequences and rapid validation unchanged). Sudden closure of 20 kg/s over 2 km of DN500, methane at 70 bar: wall jump of 34,553 Pa in isothermal case (ρc_TΔv = 34,562 Pa) and 43,528 Pa in isentropic case (ρc_sΔv = 43,503 Pa), i.e. +26%; reflected wave return of 11.92 s versus 2L/c_T = 11.79 s and 9.46 s versus 2L/c_s = 9.37 s; balance error ≤ 1.2·10⁻¹⁶ in storage. Domain: a few minutes, without thermal exchange. [Isentropic storage](model/02-pipe.md#thermal-relaxation-storage) |

Note of December 25, 2026: this option is no longer the means to obtain the wave speed of fast transients. Thermal relaxation storage has become the default and assigns `c_s` to fast maneuvers and `c_T` to slow variations without any tuning; `isentropic` remains a limit with no exchange, upon request. The imprint now always specifies the law, including `isothermal`; its absence in a previous imprint is interpreted as `isothermal` ([pipeline storage](model/02-pipe.md#thermal-relaxation-storage)).

### 2.2 Corrections with no effect on published values

- **Monitoring**: A minute with a mass balance clearly negative (residue plus half-width under guard) is now marked as abstention instead of being declared healthy. Chains 40, 42, 45, 46, and 47 replay and yield the same verdicts.
- **Calibration**: χ², degrees of freedom, and p-value published; warning when roughness and efficiency are calibrated on the same pipe, and beyond a normalized conditioning of 30; bounded intervals at declared bounds. Calibrated values remain unchanged. These fields are not yet exposed by the API.
- **GERG**: A liquid-type root (below Kay's pseudo-critical temperature and above its density) is now rejected instead of being published. Transport gas up to 150 bar and 220 K remains accepted.
- **Table-dependent sources**: Exact error message instead of "outside the simplex".
- **Super-elevation exceeding length**: rejected during network validation.
- **Server**: Permissive CORS removed; in anonymous mode, unexpected `Host` and third-party `Origin` are rejected; mesh, duration, and step count are bounded before allocation; a large result is no longer reserialized on a server thread; the base lock is recovered; errors 413 and JSON in common format; the editor records a network exceeding 2 Mio (GasLib-4197 weighs 2.26). See [deployment](../../deployment/README.md).
- **Frontend**: Layer of calls to v1 routes removed (8,400 lines), HTTP errors in French.
- **Continuous Integration**: Speed measurement in alternating base/head cycles, decision based on median ratios, blocking only on merge requests. See [tests](../testing/README.md).

### 2.3 Revision of the fixed protocol of the D02 dynamic series

The sources of estimator D02 (`state_estimation.rs` and `state_estimation/mesh.rs`) are fixed by fingerprint in the protocol of the [D02 dynamic series](validation/series/d02-dynamic/README.md). By author's decision, this protocol was revised on December 24, 2026, to apply three corrections: only the fingerprints of the two sources change; the criteria, cases, reference, and expected rejection remain identical. Both public runs have been replayed: all four comparisons still pass. The previous version reproduces at revision `0560cddf`.

- **E-09, window**: factor n/(n − 2) on residual variance (see 2.1 for values).
- **E-07, offset calibration**: at least 10 coincidences instead of 3. The acceptance tests use 118 to 120: no results change.
- **E-08, mesh**: a zero-standard-deviation injection is excluded, as a pressure, and the instant is rejected (`FlowMissing`); during reconstruction, it is treated as unobserved. No acceptance test declares an injection with zero standard deviation. On the single pipe, a zero-standard-deviation flow remains accepted as exact: the frozen acceptance test R12 declares this, and a rejection or floor would alter this test. This remainder is documented in the [model](model/12-offline-estimation.md).

## 3. Open findings

None invalidates a published result. They bound the domain of application or indicate an improvement.

| Ref. | Finding | Order of magnitude | Proposed sequence |
|---|---|---|---|
| T2 | The soil is a single capacity in a ring. | Flow to the soil after a step, relative to a fine radial diffusion: 0.19 at 1 h, 0.71 at 1 day, 1.22 at 7 days, 1.31 at 30 days. | Ring structure with log-spaced annuli. |
| T3 | The absolute flow floor of local error (10⁻⁶ kg/s) forces small steps when a flow reverses. | Time step of about 6 s instead of 190 s on a 10 kg/s reversal (estimate). | Relative floor with respect to a reference flow. |
| T4 | The linepack per cell is a trapezoid in ρ. | −0.2% for 70 → 60 bar in a cell, −0.9% for 70 → 50 bar. | Exact average over the p² profile. |
| T5 | The default mesh (45.6 km in Euler, 13.4 km in TR-BDF2) comes from the inverse CFL limit, without spatial accuracy criterion. | — | Fix `max_cell_length_m` to study a front. |
| P-2 | The Newton step criterion accepts a damped step. | Rounding level for tested cases. Requiring a full step causes two failures at tolerance 10⁻¹¹. | Explicit rounding floor. [Numerical](model/07-numerics.md) |
| P-3 | Pipes are scaled by a global reference pressure. | 0.2 to 2% error allowed on friction of a pipe at 1 bar in a 67 bar network. | Scaling by pressure zone. |
| P-4 | One cell per pipe in steady state. | 0.012 % of Δp at 250 kg/s over 100 km of DN900 flat; 0.34 % with 300 m of elevation and an outlet at 23 bar. | Automatic meshing or Richardson indicator. |
| S-2 | In N-1 with fixed controls, a machine failure stops the station without bypass. | An "isolated outlet" verdict may originate from the model. | Forced bypass when the station declares one. |
| S-3 | The power margin of drivers jumps when power crosses zero. | Convergence only via IPOPT. | Smooth connection. |
| S-4 | A piston with zero maximum torque can never compress (`compressor_2` from GasLib-582). | — | State this in the piston card. |
| S-5 | Infeasibility proofs are structural (islanding, global balance). | A capacity limited by pressure remains "unresolved". | Proof by flow cut during relaxation. |
| S-6 | The pressure loss at the suction port uses the volumetric density at suction temperature. | Underestimated dynamic loss of about 10%, a few hundredths of bar. Only GasLib-24 and 582. | Local unknown or fixed point. |
| G2 | The 0.95 factor in the H₂ diluted viscosity term could not be found in the source. | Pure H₂ at 298 K and 1 bar: 8.39 µPa·s versus 8.90 reference value. Validation only valid above 10.7 bar. | Re-read the article, add scattered points. |
| G4, G7 | Papay, AGA linear, and the extended GERG domain trigger no warnings. | Pure H₂ at 70 bar under Papay: Z = 1.000 versus 1.043. | Publish a warning from result assembly (domain functions exist). |
| E-04 | The estimation does not identify the faulty sensor. | — | Largest normalized residual from three sensors. |
| E-05 | A single anchor in conflict raises the window flag. | Simulated false alarm, three sensors without bias: 0.1 % for 5 anchors, 16 % for 900. | Šidák threshold. |
| ING-05 | Parallel assembly is not activated in any study. | Estimated gain of 1.3 to 1.6 with four wires on large transients. | Activate beyond a mesh threshold, with sequential/equalization test. |
| ING-02 | No calculation cancellation when client disconnects; no maximum delay for the map reader. | — | Cancellation token, delay. |
| ING-13 | No dependency auditing in CI. | — | `cargo-deny`. |

Corresponding range limits are re-stated in [limitations](limitations.md).
