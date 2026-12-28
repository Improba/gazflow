# R23 · Dissociation of CH₄ and CO₂ hydrates at two cage sizes

**Part of the mixing error is corrected, but the improvement does not generalize.** At 280.3 K, for the same pure pressure measurements, the bias on the 29 Ohgaki mixtures decreases from +343 to +68 kPa. The direct calculation improves the mean for Servio but degrades it for Seo and Unruh. The [E08 diagnostic](../../../model/hydrates-e08.md) continues to leave water and hydrates indeterminate for mixtures.

[Protocol](protocole.en.md) · [Experimental calculation](../../../../../scripts/hydrates-e08/mixture.py) · [Comparison](confrontation.py) · [SRD Results 156](resultats.json) · [Confirmation](confirmation.en.md) · [Tests](test_cages.py)

## Comparison by publication

The CO₂ fraction in the gas **at equilibrium** is fixed on a dry basis. The pressure calculation uses the measured temperature. The inverse calculation uses the measured pressure. Both errors describe the same experiment. The bias is the mean of calculated minus measured values. The other error columns give mean absolute values, reported as percentages relative to each measured pressure. No row has been used to tune the GazFlow calculation parameters.

| Experiment | Mixtures retained | Computation | Bias in p (kPa) | Pressure error (kPa) | Pressure error (%) | Temperature error (K) | Maximum absolute value in T (K) |
|---|---:|---|---:|---:|---:|---:|---:|
| Ohgaki | 29/29 | Harmonic | +162.56 | 173.28 | 4.40 | 0.361 | 0.663 |
| | | Two cages | −4.28 | 19.21 | 0.47 | 0.042 | 0.104 |
| | | Two cages on Holder | −86.49 | 93.01 | 2.14 | 0.195 | 0.426 |
| Seo | 14/19 | Harmonic | +49.70 | 71.97 | 2.38 | 0.189 | 0.457 |
| | | Two cages | −60.84 | 86.45 | 2.82 | 0.250 | 0.556 |
| | | Two cages on Holder | −122.48 | 124.37 | 3.97 | 0.337 (13) | 0.603 |
| Servio | 14/17 | Harmonic | +116.79 | 170.64 | 5.86 | 0.470 | 0.849 |
| | | Two cages | +43.10 | 124.58 | 4.37 | 0.402 | 1.046 |
| | | Two cages on Holder | −44.75 | 129.88 | 5.06 | 0.431 | 0.806 |
| Unruh | 12/17 | Harmonic | −255.82 | 255.82 | 7.43 | 0.639 | 1.380 |
| | | Two cages | −426.74 | 426.74 | 11.84 | 1.138 (11) | 1.617 |
| | | Two cages on Holder | −463.72 | 463.72 | 12.79 | 1.201 (11) | 1.872 |

For the 69 mixtures retained, all pressure roots exist. The reduced temperature distributions are indicated in parentheses. At the Unruh line 5, no enclosed temperature is provided for either of the two cage variants at 5 171 kPa. The same situation occurs for the Seo line 24 at 5 000 kPa with the Holder variant. Thus, the average temperatures do not always compare the same points. At Servio, although the direct calculation average improves, the maximum increases from 0.849 to 1.046 K.

### Distinguish between errors from pure gases and the effect of mixing

The [previous test](../melanges50/README.md) uses pure pressures from Holder and a weighted harmonic mean from Lipenkov and Istomin. The variant "two cages on Holder" retains the same pure pressures but alters the species combination method. Among the four publications, the pressure gain of this variant is observed only in Ohgaki and Servio.

For Ohgaki's isotherm, the two **measured** pressures can also be imposed (5 460 and 3 040 kPa for CH₄ and CO₂). The +68.06 kPa bias with two cages stays positive on all 29 rows, compared with +343.23 kPa under the harmonic rule. Perturbing each pressure by ±5 kPa and the CO₂ fraction by ±0.01 at the exact common temperature leaves all 16 corners per mixture on the positive side for 27 rows, compared with 29. This sweep does not bound the interior points. The direct bias of −4.28 kPa therefore still conceals a cancellation. In this direct calculation, the pure CH₄ and CO₂ pressures differ from the measurements by −97.32 and −56.23 kPa.

To reproduce line 30 from the reservoir root, take 6.5 mol% CO₂ in the equilibrium gas. The measured value is 4 990 kPa. The calculation shifts from 4 966.70 kPa to 5 055.29 kPa when the two pure reference pressures are imposed. The sign of the deviation thus reverses on this line.

```sh
PYTHONPATH=scripts/hydrates-e08 python3 -B - <<'PY'
from mixture import pressure
print(pressure(280.3, 0.065))
print(pressure(280.3, 0.065, anchors=(5460, 3040)))
PY
```

## Sources and incompatibility between tests

The extraction checks both [NIST SRD 156 archives](../README.md#source) and retains all three-component (water, CH₄, CO₂) and three-phase (aqueous, gaseous, hydrate) datasets. The temperature window from 273.49 K inclusive to 283 K exclusive matches that of the previous test, with archived half-widths included when available. The measurement review preceded the protocol of this first comparison.

* Datasets 10 and 337, [Ohgaki et al. and Seo and Lee](../melanges50/README.md). The nine pure-component rows are handled separately. The 16 duplicates in dataset 970 are checked, then omitted from the count.
* Dataset 425, [Unruh and Katz, 1949](https://doi.org/10.2118/949983-G). The 17 lines indicate the gas phase fraction of CO₂. Pressure and temperature half-widths are missing. Only nominal values are compared. Lines 6, 12, and 15 to 17 exceed the window.
* Data sets 547 and 548, [Servio et al., 1999](https://doi.org/10.1016/S0378-3812%2899%2900084-9). Only tests without neohexane are used. The reported gas fraction is that of CH₄, complemented for conversion. The four lines of dataset 547 and lines 2 to 11 of dataset 548 fall within the window. The [method and Table 1](https://www.academia.edu/14300205/Gas_hydrate_phase_equilibrium_in_the_system_methane_carbon_dioxide_neohexane_and_water) also indicate a test at 279.7 K and 3.351 MPa without measured composition, absent from both datasets. The stated accuracy is 0.1 K and less than 0.25% of the 14,000 kPa range, i.e., 35 kPa. The numerical value of 0.25 in the NIST pressure field therefore does not justify concluding an accuracy of 0.25 kPa. The comparison of means uses nominal pressures.

An additional check after calculation reveals a model constant-independent limit. Suppose that the dissociation pressure increases with temperature and decreases with CO₂ gas fraction. At Unruh (425, line 2), 278.9 K and 53.9% CO₂ should result in a pressure lower than that of Servio (548, line 9) at 279.5 K and 49.98% CO₂. The observed values are 3,461 and 3,301 kPa, respectively. By perturbing both experiments by ±0.10 K, ±0.01 in fraction, and ±35 kPa, the order in temperature and composition remains strictly preserved, and the pressure inversion still reaches at least **90 kPa**. These perturbations are hypothetical. The inversion does not imply any measurement error and is insufficient to establish physical monotonicity.

## Confirmation from a fifth publication

[Table 6.1 in Chapter 6 of Kastanidis](https://dspace.lib.ntua.gr/xmlui/bitstream/handle/123456789/62540/Kastanidis%20PhD%20Thesis.pdf?sequence=1#page=130) distinguishes the feed composition from the gas composition after equilibration. The table values were read after the [model fingerprint](confirmation.sha256) was recorded. All 15 rows are [transcribed in order](confirmation.py). Rows 1, 2 and 5 fall outside the temperature window. The remaining 12, with 9.79 to 21.18 % CO₂ in the gas, each yield all three roots in both pressure and temperature. These tests increase the number of mixtures compared from 69 to 81 out of 97 observed, without pooling errors across publications.

| Computation | Mean absolute error in pressure (kPa) | Mean absolute relative error (%) | Mean absolute error in T (K) | Maximum absolute value in T (K) | Mean absolute error in pressure with feed (kPa) |
|---|---:|---:|---:|---:|---:|
| Harmonic | 294.04 | 8.57 | 0.776 | 1.312 | 499.09 |
| Two cages | 258.85 | 7.13 | 0.716 | 1.064 | 548.04 |
| Two cages on Holder | 435.32 | 12.33 | 1.159 | 1.577 | 671.89 |

The [detailed results](confirmation.json) show that the three methods underestimate the 12 nominal pressures. For the direct calculation, the 96 corners obtained by perturbing the three quantities with a published uncertainty type (±0.1 K, ±20 kPa, and ±0.005 in fraction) remain below a measurement of at least 90.21 kPa. This additional sensitivity does not constitute a confidence interval nor a statistical independence test.

At line 15, the 25.51% CO₂ derived from the feed differs significantly from the 9.79% in the vapor. Substituting the feed with the 12 equilibrium compositions increases the mean pressure error of the direct calculation by more than a factor of two. It is therefore unjustified to feed this function with a transported composition without first solving the phase partition. The overlap between measurements and historical sources of the correlations has not been established.

A separate test applies the 97 compositions to E08 with their nominal pressures and temperatures, common fictitious half-widths of 35 kPa and 0.10 K, and a synthetic dew point of 283.8 ± 0.1 K at local pressure. For each composition, the expected pattern remains `unsupported_composition`. This test verifies the priority of composition rejection, including for lines outside the window. It validates no humidity measurement.

## Thermodynamic calculation

The direct calculation reuses equations 2 to 4 and 9 to 12, as well as tables 1 and 4 from [Khan et al., 2020](https://doi.org/10.1007/s13202-020-00998-y), with a different approximation for the aqueous phase. It enforces the [structure I](https://doi.org/10.1021/ie504008h), consisting of two small cages and six large cages for 46 water molecules. Each cage contains at most one guest molecule. The dimensionless residue is the difference between the two following expressions, each divided by RT.

```text
H = [ln(1 + Σ Cs,i fi) + 3 ln(1 + Σ Cl,i fi)] / 23
W = [1264/T₀ − ∫(Δh/T²)dT + 0,0046 p/T] / R − ln(aw)
Δh = −4622 − 38,13 (T−T₀) + 0,141 (T−T₀)²/2
```

The integral spans from T₀ = 273.15 K to T and is evaluated analytically. The starred values in table 4 are used in SI units, with 4.6 cm³/mol converted to p in kPa. The Langmuir constants are written as C = A exp(B/T)/(101.325 T) in kPa⁻¹, with A in K/atm. The exponent imposes B in kelvins despite the header printed in K⁻¹. The normalized variant replaces only each large cage constant with [exp((23 Wᵢ − ln(1 + Cs,i fᵢ))/3) − 1]/fᵢ at the pure reference state. This is an algebraic constraint, without any cage occupancy measurement.

The fugacities fᵢ = yᵢ φᵢ p follow [Peng and Robinson](https://trc.nist.gov/TDE/Help/TDE103b/Model_Fitting_Control_Center/Activity_Coefficient_Model_Fitting/BinaryEOS-Peng-Robinson.htm). The critical points andacentric factors are rounded values from CoolProp for [methane](https://coolprop.org/fluid_properties/fluids/Methane.html) and [CO₂](https://coolprop.org/fluid_properties/fluids/CarbonDioxide.html). The binary interaction is fixed to [0.0919, Table 18 of DWSIM](https://dwsim.org/help/main/263-specialized-models-property-packages.html). The vapor root is imposed, the largest root with Z above 0.5. This numerical filter does not guarantee phase stability.

Liquid water is assumed to be an ideal solution with mole fraction aw = 1/(1 + 0,0180153 Σ kᵢ fᵢ/100). The divisor 100 converts kPa to bar. Henry's laws in mol/(kg bar) use thermally dependent inputs Q from 273 to 303 K provided by NIST for [CH₄](https://webbook.nist.gov/cgi/cbook.cgi?ID=C74828&Mask=10) and [CO₂](https://webbook.nist.gov/cgi/cbook.cgi?ID=C124389&Mask=10). This dilution approximation neglects pressure corrections to Henry's constants, activity coefficients, and water vapor in the gas mass balance. There is neither calculation of split from an inlet feed nor search for other hydrate structures.

We seek the first sign change of H − W from 1 to 8 MPa in steps of 100 kPa, requiring growth at each step, followed by 40 bisections and an absolute residual below 10⁻¹¹. The temperature inversion uses 36 bisections and checks pressure ordering at each step. Tests compare fugacities against numerical derivatives of the residual Helmholtz free energy and against a quadrature integral. These numerical checks neither validate physical assumptions nor the use in pipe networks.

## Reproduction

Since the root, in Python 3.10 or later, standard library, within the [shared CPU budget](../../../../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization). The confirmation is replayed without archives. The complete NIST comparison requires the [acquisition of two files](../README.md#reproduction). The JSON rounds results to six decimal places after statistical computation.

```sh
set -eu
D=docs/science/validation/hydrates-e08/melanges54
(cd "$D" && sha256sum -c protocole.sha256 confirmation.sha256)
python3 -B "$D/confirmation.py" | cmp - "$D/confirmation.json"
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
python3 -B "$D/confrontation.py" "$E08_CACHE" | cmp - "$D/resultats.json"
python3 -B -m unittest discover -s "$D" -v
```

This calculation provides neither local dew point, nor water balance, nor pipe threshold. The [dew point deviations](../rosee42/README.md) and exclusions for pure methane remain in force.
