# E08 · Free water and methane hydrates

## Equilibrium of a methane and carbon dioxide mixture

The [experimental calculation using two types of cages](../validation/hydrates-e08/melanges54/README.md) employs the gas phase composition at equilibrium, Peng-Robinson fugacities, and a solubility correction. The report provides the equations, parameters, rejections, and errors by publication. For the 29 Ohgaki mixtures at 280.3 K, under the same pure pressure measurements, the mixture bias decreases from +343 to +68 kPa. The direct calculation degrades on two additional series. It remains separate from risk diagnosis. The feed composition does not replace the equilibrium vapor composition, and equilibrium does not provide a formation time.

## Diagnosis domain

The [comparison with 48 CH₄ and CO₂ equilibria](../validation/hydrates-e08/melanges50/README.md) preserves the rejections of mixtures. On the isotherm at 280.3 K, using the measured pure pressures leads to the studied rule overestimating the 29 mixture pressures.

[Offline calculation](../../../scripts/hydrates-e08/equilibrium.py) · [Sources, counterexamples, and reproducibility](../validation/hydrates-e08/README.md)

The [dissociation and dew point measurements](../validation/hydrates-e08/validation40/README.md) confirm the interest of separating the two calculations. The 22 new points in the domain are compatible with the dissociation bounds. The two dew point measurements remain above 4 K from the prototype values.

This diagnosis defines local states relative to two distinct temperatures. The dew point on liquid water is an input datum. The gas–liquid–hydrate boundary comes from archived measurements by the [NIST, SRD 156](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database). The calculation remains independent of the network solver. It neither modifies the mass balance nor the energy balance.

The [dew point calculation from water content](../validation/hydrates-e08/rosee/README.md) recovers discrepancies up to 13.523 K on the 28 compared points. The profile thus continues to require a dew point provided with its uncertainty at local pressure.

## Assumptions and inputs

The scenario is a constant-pressure cooling process, without removal of condensed water. It assumes a methane-only dry gas and a saline-free aqueous phase. The term "dry" here refers to the composition excluding water. Natural gas with multiple components, H₂, CO₂, saline solutions, methanol, or glycols are not covered.

| JSON fields | Meaning and unit |
|---|---|
| `dry_mole_fractions`, `aqueous_phase` | `{"CH4": 1.0}` on dry basis and `"pure_water"`. All other compositions are outside the domain. |
| `pressure_pa_abs`, `pressure_uncertainty_pa` | Local absolute pressure and half-width of uncertainty, in Pa. |
| `temperature_k`, `temperature_uncertainty_k` | Local temperature and half-width of uncertainty, in K. |
| `water_dew_point_k`, `dew_point_uncertainty_k` | Dew point of liquid water in the gas before cooling and half-width of uncertainty, in K. This measurement represents humidity. The calculation performs no conversion from ppm, frost point, or relative humidity. |
| `dew_pressure_pa_abs`, `humidity_source` | Pressure of the dew point measurement, identical to the local pressure, and a non-empty reference for the measurement. The uncertainty provided on the dew point must already include relevant measurement effects. |

Input uncertainties must be finite and strictly positive. The temperature and dew point ranges, including uncertainties, must remain between 273.49 and 284.01 K. The pressure interval must stay between 2.722 and 7.919 MPa absolute. Two subdomains are excluded due to experimental discrepancies. Any intersection with [3.992 · 4.354] or [5.994 · 6.434] MPa renders both states indeterminate. The bounds originate from the extraction described in the acceptance test.

## Boundary calculation

On the first resolved increasing branch of series 569 of Nixdorf and Oellrich, the calculation linearly interpolates $T$ between the two nominal pressures surrounding $p$. This estimate is used for the deviation ratio. The decisions use a wider range, under the explicit assumption of monotonicity of equilibrium temperature with pressure.

For $p \pm u_p$, the left bound is the last point $i$ for which $p_i+u_{p_i}\le p-u_p$ holds. The right bound is the first point $j$ for which $p_j-u_{p_j}\ge p+u_p$ holds. The retained range is $H=[T_i-u_{T_i}, T_j+u_{T_j}]$. No extrapolation is permitted. The uncertainty fields from NIST files are used as-is. The enclosure includes the spacing of measurements. It does not constitute a statistical confidence interval or a guarantee of validity between points.

## Interpretation and rejection

Let $X$ be the local temperature interval and $D$ the dew point interval. In strict comparisons, each endpoint is expanded by a representable floating-point value to avoid a rounded contact becoming a separation.

1. The diagnosis requires that $D$ be strictly above $H$. Otherwise, the hypothesis of initial condensation on liquid water before entering the hydrate domain is not established.
2. If $X$ is strictly below $D$, `condensation_possible` signals a potential for condensation in the cooling scenario. If $X$ is strictly above, `above_dew_point` locates the point relative to dew. Overlap makes both responses indeterminate.
3. If $X$ is strictly below $H$, `possible` signals conditions compatible with hydrate stability under the scenario assumptions. If $X$ is strictly above, `above_boundary` indicates the hot side of the reference range. Overlap yields `indeterminate` for hydrates, even if condensation is possible.

The diagnosis neither determines the amount of free water nor detects the actual presence of hydrates. It ignores external liquid inputs, thermal history, nucleation, kinetics, capillarity, and phase transport. It does not simulate deposition, obstruction, or multiphase flow. The results do not support any operational decision.

## Section-wise detection

The [profile reader](../../../scripts/hydrates-e08/pipe_profile.py) applies the same diagnosis to local states provided at a common date. Each pipe in the network is traversed from its upstream end `from`, independently of the instantaneous flow direction. A cell describes a representative value declared for its entire interval. The reader does not deduce humidity from pressures alone. It does not interpolate between measurements, does not transport water, and does not search for an extremum within a cell. A missing pipe remains visible over its entire length with an unknown state.

The [three additional tests confrontation](../validation/hydrates-e08/inversions/qureshi.md) strengthens the exclusion pattern near 4.2 MPa. It does not modify any threshold.
