# R21 · How far do passage times remain close to measurements?

**At 19.985 m from the outlet, the HEOS calculation predicts a pressure drop of 20 bar at least 74 ms too early.** Since the same drop is observed at PT201, the calculated delay is 95.214 ms. At the end of the window, after 169.531 ms, PT212 has not even reached a 18.8 bar drop. Therefore, the good agreement observed on the [first 0.719 m between sensors](../gaz_reel.md) does not extend along the entire pipe. The balance checks below are insufficient to establish the physical accuracy of the expansion process. The [wall effort calculation](../paroi/README.md) separately examines a possible cause for these discrepancies in ideal gas behavior.

## Eleven other paths from the same test

The [protocol](protocole.en.md) retains the five drops, the gas laws, and the two initial pressures without adjustment. It was set prior to the extraction of these new passages, following review of the extrema and results on PT201 to PT205. The delays from PT201 to PT206, ..., PT216 are correlated. This is a spatial transposition test on a single experiment, without any independent new experience.

The [derived record](delais.json) from the [SINTEF dataset, test 11](https://zenodo.org/records/3928227) reproduces measurements by S. T. Munkejord, A. Austeg, H. Deng, M. Hammer, H. G. J. Stang, and S. W. Løvseth, 2020, DOI 10.5281/zenodo.3928227, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The [reader](delais.py) checks the fingerprint, sampling rate, and common clock tPT. It transforms 22,184 samples per path, from −51.830 to +169.999 ms, into first-pass interpolated passages derived from the local median, temporal bounds, and return counts. The authors attribute slope changes around 180 ms to reflection at the bottom in [the article, §4.1 and Figure 7](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12). The calculation stops before the theoretical first contact with the bottom. The exact start of opening remains uncertain.

Out of 55 position-drop pairs, **42 passages are observed and predicted** within the window. Among them, 16 show at least one return above the pressure threshold. The first passage is retained. For 9 pairs, both dates are unknown beyond the window. The remaining 4 passages are predicted in the six variants but remain absent from measurements until the last sample.

<!-- chiffres:passages -->
| Sensor | Position (m) | Pressure drop (bar) | HEOS delay at 5.13 MPa (ms) | Minimum lead of prediction (ms) |
|---|---:|---:|---:|---:|
| PT212 | 19.985 | 20 | 95.214 | 74.317 |
| PT213 | 29.979 | 15 | 119.226 | 50.377 |
| PT213 | 29.979 | 20 | 143.019 | 26.512 |
| PT214 | 39.975 | 15 | 159.087 | 10.516 |
<!-- fin:passages -->

The end time of each time delay window is set at 169.999 ms minus the passage time at PT201 for the same drop. The capped error subtracts the delays after applying this limit on both sides. Double capping yields zero, without demonstrating agreement. This calculation provides a lower bound on the mean absolute error if the delays extend beyond. The columns for 42 pairs present the mean absolute error (EAM) and mean bias, computed as measurement minus estimate, based only on the available delay data from both sides. The last two columns count external predictions obtained by shifting the thresholds by ±1.2 bar and using the bounding samples. The absence of an upper bound prevents any detection of delay. These intervals are not associated with any level of confidence.

<!-- chiffres:retards -->
| Assumed absolute pressure (MPa) | Model | Clipped MAE over 55 (ms) | MAE over 42 (ms) | Bias over 42 (ms) | Before lower bound | After upper bound |
|---:|---|---:|---:|---:|---:|---:|
| 5.13 | Ideal gas | 4.203 | 2.019 | −1.101 | 9 | 9 |
| 5.13 | Peng-Robinson | 4.520 | 2.159 | −2.003 | 13 | 0 |
| 5.13 | HEOS | 4.730 | 2.343 | −2.341 | 13 | 0 |
| 5.23 | Ideal gas | 4.406 | 2.130 | −1.292 | 12 | 7 |
| 5.23 | Peng-Robinson | 4.772 | 2.331 | −2.216 | 14 | 0 |
| 5.23 | HEOS | 5.015 | 2.558 | −2.558 | 15 | 0 |
<!-- fin:retards -->

The ranking by EAM differs from that of the five levels between PT201 and PT205. A smaller error in the perfect gas model on this path does not demonstrate superiority of its equation of state. Instantaneous opening, initial rest, and the absence of friction and thermal transfer are common to all three reference cases. The calculation by [authors, §3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=11) accounts for wall effects. The measurements here do not separate these effects, instrumental uncertainties, and boundary assumptions.

## Conservation on the first theoretical path

The [spatial control](bilans.py) uses the critical pressures computed by [isentropic integration](../gaz_reel.py). Each centered wave propagates from the outlet to the bottom at time t = L/c₀. The signs follow the [analytical reference case](../README.md), u positive toward the outlet, x positive toward the bottom. The Munkejord and al. relation (equation 3) gives

```text
u(p) = ∫ₚᵖ⁰ dp / (ρ c)       x(p) = t [c(p) − u(p)]
```

The calculation accumulates u via Simpson’s rule over regular pressure panels. It enforces monotonicity of positions and |c−u| < 10⁻⁵ m/s at the sonic limit before setting the final x to zero. It then integrates ρ, ρu, ρe, and ρu²/2 by trapezoidal rules over the volumes A |Δx|. The internal and enthalpy specific energies e and h are derived respectively from `umass` and `hmass` for real gas. The comparison follows the [Euler conservative fluxes](https://www.clawpack.org/riemann_book/html/Euler.html#Energy-conservation) with the outlet flow rate q = Aρₑcₑ imposed, constant in this solution.

```text
M − M₀ + t q = 0
P − t [A(p₀−pₑ) − q cₑ] = 0
E − E₀ + t q (hₑ + cₑ²/2) = 0
```

The [calculation report](bilans.json) preserves the three residuals and integrals at 256, 512, and 1,024 panels. The six variants reduce each residual by a factor exceeding 3.5 upon doubling. At 1,024 panels, the absolute maxima remain below 2.2 × 10⁻⁷ kg, 1.3 × 10⁻⁴ N·s, and 0.077 J. The verification focuses on spatial quadrature. The time step arises from similarity and no temporal integrator is tested.

<!-- chiffres:sonique -->
| Model at 5.13 MPa | Sonic pressure (MPa) | First contact (ms) | Mass flow (kg/s) | Mass released (kg) | Outgoing pressure work (kJ) |
|---|---:|---:|---:|---:|---:|
| Ideal gas | 1.43169 | 179.744 | 9.168 | 1.64785 | 96.170 |
| Peng-Robinson | 1.39876 | 176.186 | 9.312 | 1.64059 | 90.054 |
| HEOS | 1.39715 | 174.773 | 9.260 | 1.61841 | 89.683 |
<!-- fin:sonique -->

In HEOS at 5.13 MPa, the integrated flow carries 376.374 kJ using the [default energetic reference of CoolProp](https://coolprop.org/coolprop/HighLevelAPI.html#reference-states). Omitting the pressure work term t q pₑ/ρₑ would miss 89.683 kJ. Shifting both e and h by a constant C shifts the exported energy by C t q and the energy residual by C times the mass residual. Therefore, the raw exported energies from different reference laws cannot be directly compared.

**These balances verify the theoretical calculation only.** The workbook does not measure the outlet flow rate or the sonic state at the exit. Spatial integration and flow rates share the same thermodynamic laws. The [rejection E06](../../README.md) remains in force. A physical qualification still requires independent measurements of flows and boundary conditions, a full model validation, and expert review.

## Replay

Since this folder, Python 3.12 and CoolProp 8.1.0, as for the [real gas benchmark](../gaz_reel.md). Define `AZOTE_XLSX` with the path to the [original workbook](https://zenodo.org/records/3928227/files/Exp11_N2_51.3bar_10.0C.xlsx?download=1) outside the repository. The five tests without workbook reload archived delays, apply censures and rejections, recalculate balances, and verify the ideal case against its analytical primitives. The sixth test replays the workbook.

```sh
set -eu
out=$(mktemp -d)
nice -n 18 python3 -B delais.py "$AZOTE_XLSX" > "$out/delais.json"
cmp delais.json "$out/delais.json"
nice -n 18 python3 -B bilans.py > "$out/bilans.json"
cmp bilans.json "$out/bilans.json"
AZOTE_XLSX="$AZOTE_XLSX" nice -n 18 python3 -B -m unittest -v test_trajet.py
```
