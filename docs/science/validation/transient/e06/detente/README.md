# R21 · First expansion path in a perfect gas

**The ideal reference reaches Mach 1 at the outlet immediately upon opening.** The subsonic operating mode of the network engine is thus exceeded at this boundary. In SINTEF test 11, the pressure drop delays between PT201 and PT205 are 65 to 143 µs shorter than those in the reference case. Sensitivity to measurements prevents concluding on the origin of these discrepancies. The comparison concerns the [autonomous analytical calculation](detente.py). The [rejection E06](../README.md) and GazFlow limits remain valid.

The [sensitivity to real gas laws](gaz_reel.md) reproduces the same passages using Peng-Robinson and HEOS. It remains outside the network solver.

## Receivable observations

The [original spreadsheet](https://zenodo.org/records/3928227) originates from S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang, and S. W. Løvseth, SINTEF Energy Research, 2020, DOI 10.5281/zenodo.3928227, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The [reader](essai11.py) reuses the [spreadsheet audit](../azote/README.md) to verify fingerprints, columns, and units. Derived results reproduce the intervals of the initial passages and the transformations below.

The [protocol](protocole.en.md) was written before the extraction of the passages, after consultation of the extrema. The five pressure paths share the clock `tPT`. The distances at opening at 10 °C are 0.080, 0.180, 0.280, 0.484, and 0.799 m. The file provides 7,183 samples per path from −51.830 to +19.991 ms, spaced at 8 to 11 µs. The authors describe the velocity measurement derived from the first five high-pressure sensors and the influence of position, time, filtering, and pressure uncertainties. [Munkejord et al., Energy 211, §2.4.3 and §4.2](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=10)

For each path, the drop is calculated from its median between −45 and −5 ms. The first passage between two samples is linearly interpolated. The 25 passages appear in order of position, and no return above the corresponding pressures occurs until the end of the window. The observed velocity is the negative of the regression slope of `t = b + ax` over the five positions. The delay uses only the two endpoints. A common time shift is subtracted, as a constant pressure offset specific to each device. No curve is realigned to a presumed rupture instant.

| Local drop (bar) | Observed delay (µs) | Ideal delay (µs) | Observed velocity (m/s) | Ideal velocity (m/s) | Sensitivity of observed velocity (m/s) |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 2 105.2 | 2 169.9 | 340.76 | 331.35 | 325.08 to 357.25 |
| 5 | 2 227.8 | 2 296.5 | 322.09 | 313.08 | 308.07 to 336.51 |
| 10 | 2 477.3 | 2 565.7 | 289.47 | 280.24 | 274.69 to 305.30 |
| 15 | 2 835.9 | 2 949.2 | 252.89 | 243.79 | 238.41 to 269.25 |
| 20 | 3 402.8 | 3 546.1 | 211.40 | 202.76 | 195.88 to 229.37 |

The [sensor-level detail](confrontation.json) contains the bounding timestamps, drops, maximum regression residuals, and two initial pressure hypotheses. At 5.13 MPa absolute, the reference case underestimates the propagation velocity in the range of 8.64 to 9.41 m/s. With 5.23 MPa absolute and an alternative sensitivity hypothesis based on a 1 bar shifted reference pressure, the sign of the error persists. These velocities describe pressure levels, distinct from gas particles and the wave front.

The authors provide an expanded uncertainty of 60 kPa on a pressure. Here, the pressure difference is perturbed by ±120 kPa by adding the two amplitudes. Accordingly, the raw external dates bracketing the transitions to the two perturbed levels are taken. Each date contributes to the slope with coefficient `(xᵢ−x̄)/Σ(xⱼ−x̄)²`. The sign of this coefficient determines which endpoint is used for each bound. All ideal velocities fall within the obtained ranges. **These ranges have no associated confidence level.** Error correlation, actual positions, response delays, and filtering are not characterized here. The velocity uncertainty example in Table 5 of the authors refers to test 8. [Metrological analysis, §2.4](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=9)

## Solution by similarity

We assume a pipe of constant cross-section `A`, an initially uniform and steady-state perfect gas, an instantaneous full opening at `x=0`, and a closed bottom at `x=L`. The coordinate x increases toward the bottom. The velocity u is positive in the outlet direction. The Euler flow is one-dimensional and isentropic, with no friction or heat transfer. We stop at `t=L/c₀`, the first contact of the wave with the bottom. The external jet and the disk opening process are excluded.

In the centered expansion, the invariant `u + kc = kc₀` and the characteristic `x/t = c−u` determine the state. With `k = 2/(γ−1)`, `c₀² = γRT₀` and `ρ₀ = p₀/(RT₀)`, it comes

```text
y = c/c₀ = (k + x/(c₀t))/(k+1)
u = kc₀(1−y)
p = p₀ y^(k+2)       ρ = ρ₀ y^k       T = T₀ y²
```

This pressure is that from [Cleaver and Cumber, equation 5](https://www.icheme.org/media/10230/xv-paper-15.pdf#page=3). The [construction via invariants, Stanford AA214, p. 36](https://web.stanford.edu/group/frg/course_work/AA214/CA-AA214-Ch5.pdf#page=37) uses the opposite spatial direction. Upstream of the head, at `x ≥ c₀t`, the gas is at rest. The calculation is bounded by `1,1 ≤ γ ≤ 5/3` and `0 < p_ext < p₀`.

At the outlet, the radius `x/t=0` yields `u=c` and the critical pressure `p* = p₀ [k/(k+1)]^(k+2)`. This is the ratio of the unsteady wave originating from rest. If `p_ext ≤ p*`, the outlet internal pressure equals `p*`. Otherwise, it equals `p_ext` and a subsonic plateau of this state extends up to `x = (c_e−u_e)t`. This boundary model remains an imposed assumption in the reference case.

For a level `p` between the outlet pressure and the initial pressure, the propagation speed is `w = c₀ [(k+1)(p/p₀)^(1/(k+2)) − k]`. The first time instant at which the pressure is less than or equal to `x/w` occurs when `w>0` and this time belongs to the first path. The code returns `None` if the level is not reached during this path. At the outlet, a threshold crossed by the initial jump is dated `0⁺`. The value at `t=0` is that of rest. A level equal to `p₀` is already reached everywhere at the origin.

## Balance of the ideal reference case

The length and diameter used are 61.654 m and 40.8 mm. The values 283.15 K and 5.13 MPa reproduce the nominal conditions of [Test 11, Table 6](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12), with the explicit assumption of absolute pressure. The back pressure fixed at 0.1 MPa, the initial rest state, and `γ=1,4` as constant are assumptions. The [molar mass NIST](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7727379&Mask=1) of 28.0134 g/mol and the [molar constant CODATA](https://physics.nist.gov/cuu/pdf/JPCRD2022CODATA.pdf#page=50) yield `R = 296,803052 J/(kg K)`.

The program integrates separately in space the mass, the momentum directed toward the outlet, and the internal energy plus kinetic energy. In the expansion zone, `dx = c₀t(k+1) dy`. The primitives of `y^k` and `y^(k+2)` provide mass and internal energy. For the two velocity moments, the calculation integrates `s^m (1−s)^k` with `s=1−y` and `m=1,2` via binomial expansion up to the 48th term to avoid subtractions of close values. In the retained range, `0 ≤ s ≤ 1/4` and `3 ≤ k ≤ 20`. Uniform regions are added by their length. Variations are compared to boundary fluxes, which are constant during the first path, including pressure work and bottom effort.

```text
q = Aρ_e u_e
ΔM = −t q
ΔP = t [A(p₀−p_e) − q u_e]
ΔE = −t q [γRT_e/(γ−1) + u_e²/2]
```

The [numerical reference](reference.json) gives an initial speed of 343.010 m/s, a critical pressure of 1.43169 MPa, and a first path duration of 179.744 ms. Over this interval, 1.64785 kg and 403.913 kJ exit the ideal volume. The selected measurements do not allow control of these flows, of the sonic state at the outlet, or of the balances. The possible initial circulation, the actual disk opening, the real properties of nitrogen, the interfacial exchanges, and the evolution after reflection remain outside this comparison. No safety conclusion nor extension to accidents, shocks, or phase changes can be drawn.

## Reproduction

Python 3.10+ standard. From the root of the repository, define `AZOTE_XLSX` with the path to the [original spreadsheet](https://zenodo.org/records/3928227/files/Exp11_N2_51.3bar_10.0C.xlsx?download=1). The file remains outside the repository. The eight controls without a spreadsheet are independent. The ninth replays the measurements. A failure in verifying the spreadsheet or the protocol results in exit code 2.

```sh
D=docs/science/validation/transient/e06/detente
python3 -B "$D/detente.py" > reference-rejouee.json
cmp "$D/reference.json" reference-rejouee.json
nice -n 18 python3 -B "$D/essai11.py" "$AZOTE_XLSX" > confrontation-rejouee.json
cmp "$D/confrontation.json" confrontation-rejouee.json
AZOTE_XLSX="$AZOTE_XLSX" nice -n 18 python3 -B -m unittest discover -v -s "$D" -p test_detente.py
```

The [tests](test_detente.py) verify the two outlet regimes, rejections, and crossing the horizon, the rational case `γ=7/5`, the balances related to 10⁻¹², and the spatial integrals by independent Simpson's quadrature at 2 × 10⁻¹⁰ relative to the reference. A second pressure quadrature adopts `w = c − ∫ₚᵖ⁰ dp/(ρc)` from Munkejord et al., equation 3. The 32 extreme combinations of five synthetic dates verify the regression bounds. These tolerances concern internal calculations.
