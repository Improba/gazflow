# Independent comparison of R21 thermal exchanges

In Plotnikov and Osipov’s pulsed air tube, the fixed Colburn law from benchmark R21 predicts an average coefficient of **97.73 W/(m² K)** based on axial velocities read. The local wall-measured coefficient averages **168.41 W/(m² K)** over the same 57 pairs. On the nitrogen test’s reserved temperatures from SINTEF, adding finite wall capacity reduces the average error after arrival from 27.90 to **14.01 K**, at identical friction and without probe model.

[Protocol](protocole.en.md) · [Figure sources and reading](sources.md) · [Results on air](colburn.json) · [Results on nitrogen](temperatures.json)

## Forced convection, pulsed air

The [calculation](colburn.py) uses air properties at 295.15 K and 98 kPa, without any adjusted parameter, and evaluates exactly the benchmark closure in its form as an exchange coefficient. The figure provides the coefficient $h$. The recovery factor is involved in the temperature difference used to compute the flow. The obtained Reynolds numbers range from 21,272 to 70,214, for Pr = 0.708. Using the axial velocity as an approximation of the volumetric velocity, the calculation variations follow those of the measurements (descriptive correlation of 0.892). The mean absolute error reaches 70.67 W/(m² K). The calculation remains below the 57 lower bounds of the local coefficient after expansion by the published and read margins. The smallest separation between the envelopes is 20.68 W/(m² K). [Plotnikov and Osipov, figure 4](https://pdfs.semanticscholar.org/50a8/e96425acf991d5923cda28c3cea983f23e23.pdf#page=6)

The upper bound combines the relative velocity at +5.3% and +1 m/s, the extremes of 98.0 ± 0.2 kPa, 22 ± 1 °C, and a diameter of 30 mm at ±0.6%. The lower bound of the coefficient subtracts 10.9% and 3 W/(m² K). These are added margins, without associated confidence level. Assuming a volumetric velocity lower than the axial velocity, this assumption overestimates the Colburn prediction. This hypothesis may fail near certain pulsating flow instants. The measured coefficient characterizes a local wire and the thermoanemometric method, while the calculated coefficient represents an average exchange over the cross-section. The amplitude deviation is thus a conditional comparison. At interpolated intersections at 25 m/s, the largest deviation between the rising and falling phases reaches 14.05 W/(m² K). It remains below the cumulative margin of 44.21 W/(m² K), even before propagating the velocity uncertainty and wire response.

After the first comparison, the steady-state case of the same device was also restarted, Figure 10, to reduce the effect of a possible sensor scaling offset on the diagnosis. Among 12 pulsed points with comparable velocity interpolated between steady-state symbols, the pulsed-to-steady-state ratios range from **1.13 to 1.59**. Eight ratios remain above 1 after adding the same margins to both series and considering velocity variation along both axes. Two pulsed points fall outside the overlap as soon as these margins are applied and are excluded. The calculation is based on a linear steady-state interpolant between measurements. [Plotnikov and Osipov, Figure 10](https://pdfs.semanticscholar.org/50a8/e96425acf991d5923cda28c3cea983f23e23.pdf#page=9)

At fixed properties and unidirectional flow, the Colburn power 0.8 is concave with respect to velocity. For a mean corresponding to Re > 10,000, the mean of the instantaneous coefficient is at most the steady-state coefficient evaluated at the mean velocity. The turbulent threshold can only lower this bound by nullifying the transfer at low velocities. The relative comparison thus invalidates this quasi-steady-state assumption under conditions where the published velocity corresponds to flow rate. A flow reversal or correlated property variations could invalidate this assumption. This limit does not determine any transferable correction factor for nitrogen expansion.

## Reserved temperatures, Test 11 on nitrogen

The instrumented copy of the [thermal bench](../thermique40/README.md) retains its four variants and preserves the same pressure reference PT201. It reads 169 samples per channel from the 23 gas thermocouples. For the eleven gas channels with local pressure, the arrival score begins at the observed drop from 2 bar to this pressure. The four triplets at different azimuths facilitate the examination of the representativeness of the section-averaged gas. The thermocouples advance 9 mm into the tube. Each variation is referenced to the pre-transient median of the channel.

The errors below are weighted by sample. The full window comprises 3,887 temporal pairs, compared to 1,354 after the arrival of the wave at positions where local pressure is also available. The table provides the mean absolute calculation errors at 2,048 cells, in kelvins.

| Variant | Full window, instantaneous probe | After arrival, 0 ms | After arrival, 10 ms | After arrival, 30 ms |
|---|---:|---:|---:|---:|
| Darcy 0.010 without heat exchange | 11.95 | 26.63 | 23.18 | 16.65 |
| Haaland without heat exchange | 12.57 | 27.90 | 24.35 | 17.64 |
| Haaland with wall at imposed temperature | 5.73 | 12.31 | 10.38 | 6.42 |
| Haaland with 32 layers of steel | 6.43 | 14.01 | 11.89 | 7.62 |

With the finite wall and an instantaneous probe, the bias after arrival is −14.01 K. The calculated gas is systematically colder on these 1,354 samples. The wall at imposed temperature yields temperatures closer to measurements here. The previous comparison of pressures slightly favored the finite wall (0.211 bar versus 0.214 bar after arrival). Changing the number of cells from 1,024 to 2,048 modifies the average errors after arrival by less than 0.032 K across the variants and probe responses tested. The maximum azimuthal dispersion in the four triplets ranges from 0.36 to 1.95 K within this window. It documents the dispersion of probes in the experiment and does not resolve the difference between local measurements and average cross-sectional values. [Previous pressure benchmark](../thermique40/README.md)

The eleven thermocouples declared as wall measurements in the spreadsheet provide 168 samples within the window. The depth and dynamics of the wall sensors are not established. The exploratory comparison uses the two extreme layers of the model at the axial position of each channel. For gas thermocouples, two additional response times of 10 and 30 ms measure the sensitivity of the comparison. The 30 ms mentioned in the article refers to test CO₂ 8. No response time is adjusted to observations. At TT219, the minimal measured variation is −0.281 K, with a pre-transient spread of 0.225 K. At the same position and on the same instants, the inner layer of the calculation drops by 6.96 K and the outer layer by 0.008 K. This comparison illustrates the importance of sensor depth. The energy balance between gas and steel closes to better than 4 × 10⁻⁸ J on both grids. It verifies the numerical exchange between media.

Benchmark E06 retains its perimeter and its rejections. Air observations test the convective closure in a smooth tube. The nitrogen series tests additional observables from the first path in the same setup. A network accident qualification always requires validation of the boundary conditions, the flow rate, the corresponding pipe, and the fluid, as well as an expert review.

## Reproduce

In this directory, with Python 3.12, NumPy, and CoolProp 8.1.0, define `ESSAI11` as the absolute path of the sealed public spreadsheet. The replay of temperatures also requires g++. Results may vary in the last digits depending on the platform.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_experience.py
out=$(mktemp -d)
python3 -B colburn.py > "$out/colburn.json"
python3 -B temperatures.py "$ESSAI11" > "$out/temperatures.json"
cmp "$out/colburn.json" colburn.json
cmp "$out/temperatures.json" temperatures.json
```
