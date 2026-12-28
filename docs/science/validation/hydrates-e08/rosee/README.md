# E08 · Can the dew point be inferred from the methane moisture content?

**The calculation yields excessively large deviations, rendering it unfit to replace the input data from [R23](../README.md).** At 283.89 K, the six measurements by Frost and al. yield an average absolute error of 4.047 K. Only one temperature measurement falls within the range obtained by perturbing pressure and water content. The test evaluates a branch of equilibrium involving liquid water. It does not determine which phase appears first during cooling.

The [comparison with Bukacek](bukacek/README.md) is based on the same archives. The six measurements at 283.89 K lie outside the published domain of this correlation, which also excludes the entire R23 range.

## Equilibrium data and results

The [aggregated results](confrontation.json) come from two public files of the [NIST ThermoML archive](https://doi.org/10.18434/mds2-2422). SHA-256 hashes identify the versions read by [the program](confrontation.py). No adjustments are applied to these measurements. The choice of domain and examination of results are exploratory.

* [Frost et al., J. Chem. Eng. Data 59, 2014](https://trc.nist.gov/ThermoML/10.1021/je400684k.html). Binary series 1 and 2 provide respectively 22 pressures and 23 water vapor mole fractions. The common key is the exact pair (temperature in K, methane mole fraction in liquid). It identifies 22 unique pairs. The 22nd row of the second series lacks a pressure value. A join on rank would have assigned the last pressure to the wrong water content. Series containing methanol are excluded. The retained points range from 283.89 to 323.56 K and from 4.78 to 19.49 MPa.
* [Fonseca and von Solms, Fluid Phase Equilibria 329, 2012](https://trc.nist.gov/ThermoML/10.1016/j.fluid.2012.05.024.html). Series 2 directly reports six pressures as a function of temperature and the mole fraction of water in the gas, spanning 298.21 to 303.28 K and 5.246 to 12.345 MPa. Series 1 covers liquid composition. The two papers share an author. Neither independence of the instrumentation nor the absence of overlap with the sources of HEOS parameters has been established.

The equilibrium pressures in kPa are taken as absolute. The test reconstructs a temperature from the pressure and the water content of the gaseous phase in equilibrium. These temperatures do not come from direct dew point measurements obtained by cooling a network sample.

<!-- chiffres:rosee -->
| Series | Pairs | Bias (K) | Mean absolute error (K) | Maximum absolute error (K) | Temperatures in sensitivity range |
|---|---:|---:|---:|---:|---:|
| Frost, all points | 22 | −1.221 | 3.746 | 9.140 | 6 |
| Subset at 283.89 K | 6 | −3.257 | 4.047 | 5.148 | 1 |
| Subset above 284.01 K | 16 | −0.457 | 3.634 | 9.140 | 5 |
| Fonseca and von Solms | 6 | −8.693 | 8.693 | 13.523 | 0 |
<!-- fin:rosee -->

The bias is the mean of the calculated temperatures minus the observed temperatures. The cut-off at 284.01 K corresponds to the upper temperature limit of the [existing diagnostic](../../../model/hydrates-e08.md). It neither evaluates the uncertainties of the diagnostic nor its pressure exclusions.

The combined expanded uncertainties of ThermoML carry a 95% coverage factor. At each pressure, the nominal value and both ends of its interval are assessed. At Frost, these three values are crossed with the nominal and both extremes of the water fraction, resulting in nine calculations. At Fonseca and von Solms, the archive does not provide this uncertainty for the gas fraction, which remains fixed. The minimum and maximum scenarios define the range in the table. All 28 cases have calculable scenarios. These ranges are not confidence intervals for temperature. Combined errors may share components, correlations are unknown, and no additional temperature uncertainty is added. The absence of overlap is insufficient to attribute the discrepancy to a single law or a single instrument.

## Water content convention and calculation

The [prototype](rosee.py) accepts only the CH₄ + H₂O system, without salt or inhibitor. The water content w is expressed in **mg of water per m³ ideal of dry methane at 273.15 K and 101 325 Pa**. These conditions follow the [depository conventions](../../../model/00-conventions.md) with an explicit choice of Z = 1 for this conversion. A real, humid, or 15 °C volume would require a different conversion. The reference volume is used to count moles of dry gas. It does not represent a saturated state.

For the molar fraction of water in humid gas, reference conditions Pᵣ and Tᵣ, [M = 18 015.3 mg/mol](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Mask=1) and [R = 8,31446261815324 J/(mol K)](https://physics.nist.gov/cgi-bin/cuu/Value?r), the following is used:

```text
S = M Pᵣ / (R Tᵣ)
w = S y / (1 − y)
y = w / (S + w)
```

The archives measure y. Passing through w verifies the inverse conversion, without independent observation of the volumetric concentration. The unit test starts from one mole of water per thousand moles of dry methane.

At fixed pressure and gas composition, the calculation seeks the temperature that equalizes the fugacities of water in the two phases, according to the [liquid-gas equilibrium condition, DeVoe §12.8](https://chem.libretexts.org/Bookshelves/Physical_and_Theoretical_Chemistry_Textbook_Maps/DeVoes_Thermodynamics_and_Chemistry/12%3A_Equilibrium_Conditions_in_Multicomponent_Systems/12.08%3A_Liquid-Gas_Equilibria). It uses [CoolProp 8.1.0, HEOS](https://coolprop.org/fluid_properties/Mixtures.html) for the methane-water gas mixture and for pure liquid water at the same pressure. This approximation neglects dissolved methane, which is actually present in the experiments. Both branches are imposed. No global stability, ice, or hydrate search is performed.

The calculation window is from 4 to 23 MPa absolute, from 0.0001 to 0.005 in y, and from 273.49 to 340 K. It is used to bracket inversions and sensitivity scenarios. It does not constitute a validated domain. The program checks local compressibility and verifies that the logarithm of the gas/liquid fugacity ratio decreases over 17 temperatures. This survey does not prove continuous uniqueness. If the zero is bracketed, 34 bisections must bring the logarithmic residual below 10⁻⁸. An unbracketed root yields `None`; a missing or incompatible input triggers an error.

## Numerical check and replay

At three states spanning both sides of 284 K and pressures up to 19 MPa, the [tests](test_rosee.py) reconstruct gas fugacity by differentiating residual Helmholtz free energy with respect to the number of moles of water at fixed volume, temperature and amount of methane. For one initial mole of mixture, with αʳ denoting residual molar energy divided by RT, the centered derivative of (1+h)αʳ after adding h moles of water gives the logarithm of f/(yρRT), where ρ is the initial molar density. On the liquid side, starting from saturated vapor, the Poynting factor exp(∫ Vₘ dp / RT) is computed by Simpson's rule over 32 panels from the saturation threshold to the operating pressure. The ratio of the two fugacities equals 1 to within 10⁻⁷. This check uses the same equations of state via different numerical paths. The discrepancies with experiments remain unchanged.

Since this directory with Python 3.12 and CoolProp 8.1.0, preserve archives outside the repository. Without the variable `ROSEE`, five tests are autonomous and the ThermoML replay is ignored.

```sh
set -eu
export ROSEE=$(mktemp -d)
curl -fsSL https://trc.nist.gov/ThermoML/10.1021/je400684k.json -o "$ROSEE/je400684k.json"
curl -fsSL https://trc.nist.gov/ThermoML/10.1016/j.fluid.2012.05.024.json -o "$ROSEE/j.fluid.2012.05.024.json"
nice -n 18 python3 -B confrontation.py "$ROSEE" > "$ROSEE/rejeu.json"
cmp confrontation.json "$ROSEE/rejeu.json"
nice -n 18 python3 -B -m unittest -v test_rosee.py
```
