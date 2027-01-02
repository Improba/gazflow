# Compressors and compression stations

## Bypass equations and catalogue conventions

With signed mass flow q from suction to discharge and Δp = p_out − p_in,
an engaged ideal open valve imposes Δp = 0. A check valve imposes q ≥ 0,
Δp ≥ 0 and q Δp = 0. At zero flow and equal pressure both check-valve
constraints are tight. Only this law reports that coincidence. The open
valve has a single affine pressure row even at q = 0. Signed link bounds
and a commanded direction further restrict admissible flow.

The [equipment contract](../../../back/crates/gazflow-core/src/network/compression.rs)
maps the existing serialized names `native_check_valve` and
`gas_lib_open_valve` to `BypassLaw::CheckValve` and `BypassLaw::OpenValve`.
A network builder can use either law independently of the import format.
An omitted characteristic still means a check valve. Reversibility cannot
be inferred from the station name or from a negative minimum flow alone.
The [local equations](../../../back/crates/gazflow-core/src/elements/station/law.rs),
structural reduction, discrete screening and continuous search use this
same distinction. A relaxed feasibility check still needs hydraulic replay.

The [drive catalogue](../../../back/crates/gazflow-core/src/elements/station/drive.rs)
requires explicit polynomial curves with the prescribed RPM, °C and kW
basis. The compatibility constructor `from_gaslib` delegates to
`from_catalogue`. Supplying measurements alone does not define a curve.

## Height and power of a compressor

The adiabatic height from GasLib H is the isentropic work per unit mass. The suction closure uses the isentropic coefficient κ, the absolute pressure p₁, and the density ρ₁ from the EOS. With e = (κ−1)/κ and r = p₂/p₁, the height in J/kg is (p₁/ρ₁)·(rᵉ−1)/e. The quantity p₁/ρ₁ is Z₁ Rₛ T₁ for the selected gas. The suction volumetric flow rate is Q₁ = ṁ/ρ₁. The shaft power is ṁH/η. Pressures are absolute, and κ comes from the same EOS as the density.

## Discharge temperature

The compressor is adiabatic: the first law gives h(p₂,T₂) = h(p₁,T₁) + H/η, using the mass-specific enthalpy from the EOS or the study's table. GazFlow solves this equation for T₂ using Newton's method (with specific heat capacity derivative), starting from the form T₁·[1 + (rᵉ−1)/η]; the derivatives of T₂ with respect to p₁, T₁, p₂, and η are derived from the implicit function theorem, via two Newton corrections on dual numbers, as in the constant enthalpy mixture case. The energy transferred to the gas is then exactly equal to the shaft power ṁH/η, both in steady state and transient operation, and thermal energy transfer receives this discharge state. For a calorifically perfect gas, the closed-form expression is exact and remains used in its original form. A table on a single isotherm does not capture the enthalpy dependence on temperature and retains the closed-form expression. [Code](../../../back/crates/gazflow-core/src/elements/station/state.rs)

Until December 2026, the discharge temperature was given by the closed-form expression T₁·[1 + (rₑ−1)/η], accurate only for an ideal gas with constant specific heat capacity. For real gases, it neglects the Joule-Thomson effect and the deviation between the temperature exponent and κ; at transport pressures, it overestimated T₂ by 3 to 5 K and the energy returned to the gas by 10 to 38%. Check (GERG-2008, natural gas CH₄ 0.89, N₂ 0.02, CO₂ 0.015, C₂H₆ 0.065, C₃H₈ 0.01, compared to the exact variant below):

| Point | Closed-form expression | First law (GazFlow) | Exact (s and h) |
|---|---:|---:|---:|
| 50 → 70 bar, 15 °C, η = 0.80 | 319.95 K | 317.15 K | 317.17 K |
| 40 → 80 bar, 15 °C, η = 0.80 | 354.00 K | 349.33 K | 349.42 K |
| 60 → 84 bar, 30 °C, η = 0.82 | 336.58 K | 332.65 K | 332.66 K |
| 30 → 70 bar, 10 °C, η = 0.80 | 361.67 K | 357.63 K | 357.70 K |
| 70 → 85 bar, 15 °C, η = 0.75 | 309.49 K | 305.29 K | 305.30 K |

The residual error in the exact calculation, ranging from 0.005 to 0.08 K, stems from the closed height at κ suction (−0.07 to −0.19% of the exact height). Tests `discharge_temperature_closes_the_first_law_at_transport_pressure` and `discharge_temperature_derivatives_match_finite_differences` (`tests/station_state.rs`) verify point 50 → 70 bar at 0.2 K accuracy, the energy balance h₂ − h₁ = H/η to 10⁻⁹, and derivatives against finite differences. Test `real_gas_station_gives_the_gas_its_shaft_power` (`tests/steady_l5c.rs`) verifies, in a steady-state thermal calculation without a cooler, that the energy returned to the gas by the station equals the shaft power to within 0.5%.

The terminal dynamic pressure loss at the discharge port (ζ and declared diameter) is evaluated using the volumetric density at the port pressure and at the suction temperature of the station. The gas actually traversing this section is at the discharge temperature after the cooler: the volumetric density is overestimated by approximately T₂Z₂/(T₁Z₁), amounting to nearly 10% at 50 → 70 bar, and thus this pressure loss is underestimated by the same amount. Fixed losses are not affected. The correction requires an additional local unknown: the internal discharge pressure depends on this pressure loss. [Section §4.5](../../plans/plan-noyau-v2.md) · [Pfetsch et al., §2.3, height and power](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=7)

## GasLib-11 control point

The station file publishes machine `T_CS2_M4` at the inlet of `CS01_entry03_N01`. For n = 5 200 rpm and Q₁ = 4 m³/s, the nine coefficients of the height map yield 39,22017056 kJ/kg. The nine efficiency coefficients yield 0,84043116736. The two polynomials are evaluated in the proper basis (1, Q₁, Q₁²) × (1, n, n²) of the file. [GasLib-11 Data](https://gaslib.zib.de/testData.html) · [Map Format](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=12)

Pure methane at 25 bar absolute and 300 K has a density of 16,773631547108764 kg/m³ and an isentropic index of 1,3179723028445631 as calculated by NIST. With these two values, the independent calculation yields a mass flow rate of 67,09452619 kg/s, a discharge pressure of 3 226 574.514 Pa, and a power of 3 131 081.834 W. The closed-form expression would give 322,6620233 K at discharge; the first law with GERG enthalpy gives 322,0693260 K, compared to 322,0688577736 K for the exact variant below. At this pressure, the difference between the two forms is only 0.6 K: this point is insufficient to control the discharge temperature, hence the table above. [NIST methane-p25-t300](../validation/cases/gerg-nist-grid/oracle.json)

## GERG variant by entropy and enthalpy

**Status in the code.** This exact variant (`exact_gerg_compression` in `station/thermo.rs`) is a control function, tested independently against the NIST calculation. It is not linked to the station law: no option activates it during a calculation. The station height and power use the isentropic form with exponent κ; the discharge temperature uses the first law described above, with this height.

At the specified discharge pressure, the variant solves sequentially s(p₂,Tₛ) = s(p₁,T₁) and h(p₂,T₂) = h(p₁,T₁) + H/η, with H = h(p₂,Tₛ) − h(p₁,T₁). The temperature range is provided by the caller and must bracket both roots in the homogeneous gaseous phase. For the point above, the C++ NIST gives Tₛ = 319,0309179412 K, H = 39 219,2052979161 J/kg, and T₂ = 322,0688577736 K. [Independent calculation](../../../back/oracles/nist-gerg/compression.cpp)

The C++ NIST caches temperature powers between consecutive calls when temperature differences are at most 1e-7 K. During the bisection of this test, reusing this cache modifies the height by 0,00000373 J/kg. The reference calculation calls SetupGERG for each independent observation. The comparison threshold of 0.000001 J/kg remains unchanged after this correction. [NIST GERG2008 code](https://github.com/usnistgov/AGA8/blob/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C/GERG2008.cpp)

[Station commands and balances](04-station-control.md) define the expected operating modes and margins for machine compositions.

The [compressor map](turbo-gaslib.md) details the polynomials and margins. The [piston sheet](piston-gaslib.md) specifies the torque and speed domains verifiable against the catalog.

The [training and fuel](04a-drives.md) records power and consumption, with measurements GasLib-4197 and 582.
