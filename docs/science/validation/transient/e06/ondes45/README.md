# R21 · Measured wave reflections on branched air pipes

**After two periods, the oscillations at the bottoms retain only 51 to 56% of their amplitude.** The lossless first acoustic mode retains 100%. A thermoviscous variant examined after this observation yields 54 to 58%. On another benchmark, the pressure-common junction model recovers the signs of the five reflections, but systematically underestimates their amplitudes.

These comparisons involve **two autonomous analytical benchmarks**. The [separate calculation using the GazFlow engine](moteur/README.md) reuses both closed-bottom networks with an imposed isothermal wave speed. On the finest mesh, the excursion ratio reaches 77 at 113% without friction and 69 at 101% with Darcy friction. Both calculations underestimate the measured decay.

The experiments involve three pipes of identical diameter. The digital rupture splitter [40](../rupture40/methode.md) divides a section into two half-sections. Even in acoustics, an ideal transition to two half-sections would yield zero reflection at this junction prior to the return of the bottoms. None of the experiments reproduces its geometry, its two lips, or its sonic discharge. The [rejection E06](../README.md) remains in force.

[Exploratory protocol and additions](protocole.md) · [Calculation and reading of figures](methode.md)

## After several returns of the bottoms

[Yoshioka and Morikawa, 1976, fig. 8 and 9, p. 219](https://doi.org/10.9746/sicetr1965.12.215) triggered an air expansion by rupturing a membrane. Both outputs end at volumeless sensors. The trunk and branch 3 measure 15 cm. Branch 2 extends from 15 to 30 cm between networks I and II. The internal diameters are 5 mm. The measurements are oscillogram readings, with four channels corresponding to two configurations.

| Network and bottom | Period read in ms, measurement range | Lossless mode in ms | Three excursion readings in mmCE | Last / first, measurement range |
| --- | ---: | ---: | ---: | ---: |
| I, P2 | 4.77 [4.44 to 5.10] | 4.46 | 114, 88, 63 | 0.55 [0.44 to 0.68] |
| I, P3 | 4.77 [4.44 to 5.10] | 4.46 | 118, 87, 66 | 0.56 [0.45 to 0.69] |
| II, P2 | 6.13 [5.80 to 6.48] | 5.75 | 175, 131, 91 | 0.52 [0.45 to 0.59] |
| II, P3 | 5.88 [5.54 to 6.22] | 5.75 | 115, 95, 59 | 0.51 [0.41 to 0.62] |

At 343 m/s, the lossless calculation recovers the period elongation when branch 2 is doubled. The two readings from network II differ by 0.26 ms, but their ranges overlap. One cannot conclude that two distinct natural frequencies exist from these dips. The oscillations are not sinusoidal.

For a presumed step of −100 mm of water column (mmCE), the lossless mode yields a constant excursion of 230 mmCE on I and 263 and 171 mmCE on II. These are conditional estimates. The authors indicate this step as a typical value, without specifying it for each trace in figure 9. **The relative decay** is therefore more informative than absolute comparison.

| Sensitivity of the first mode | Period I / II in ms | Fraction preserved over two periods I/II |
| --- | ---: | ---: |
| Without losses | 4.46 / 5.75 | 1.00 / 1.00 |
| Viscous sublayer only | 4.59 / 5.94 | 0.69 / 0.66 |
| Viscous and thermal boundary layers | 4.66 / 6.03 | 0.58 / 0.54 |

The last line approaches central readings. The correction addresses attenuation and dispersion of a small-amplitude oscillation. It does not allow experimental separation of thermal, friction, valve opening, and higher-mode content.

## First reflection at T and Y

[Torregrosa et al., 2017, fig. 1, 3, 4 and A1](https://doi.org/10.3390/app7050480) send an air impulse into a T and a Y at 35°, each with an internal diameter of 51 mm. The number following T or Y identifies the excited branch. Outputs a and b are the other two branches, numbered in increasing order. Times refer to the first front, before reflections from open ends. Pressures are variations, median values from 1 to 3 ms after each wave front.

| Test | Incident in kPa | Reflected in kPa | Reflected / incident | Transmitted a, b / incident | Differential delays a, b in ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| T1 | 8.91 | −3.27 | −0.367 | 0.651, 0.616 | 1.11*, 0.41 |
| T3 | 7.91 | −2.93 | −0.371 | 0.685, 0.632 | 0.59, 0.52 |
| Y1 | 8.31 | −3.07 | −0.369 | 0.670, 0.620 | 0.97, 1.04 |
| Y2 | 8.71 | −3.09 | −0.355 | 0.702, 0.599 | 0.66, 1.00 |
| Y3 | 8.11 | −2.84 | −0.351 | 0.712, 0.616 | 0.79, 1.00 |
| Acoustic node | Imposed | −⅓ of incident | −0.333 | 0.667, 0.667 | 0.44, 0.44 |

The model yields reflected returns that are too weak, ranging from 0.14 to 0.30 kPa in absolute value. Over the five tests, the combined range of reflected ratios spans from −0.380 to −0.343 as the threshold and pixel reading vary. Amplitude windows contain 26 to 29 readable columns out of 29. This sensitivity neglects wave separation biases and trace superposition.

The differential delay subtracts the average of incident and reflected times from the transmitted time. It should represent the 15 cm downstream in the point model. The six delays at the Y are longer, even when threshold, reading, and wave speed are varied, as expected by the protocol. The exact position of the acoustic center and length corrections are missing to isolate a propagation bias.

* On T1 toward port 2, the green trace disappears beneath the purple. The isolated first crossing would yield 0.62 ms instead of 1.11 ms for three consecutive columns. This delay is physically unexploitable.

## Reproduce

Since this folder, Python 3.10 or later, standard library. Archived readings are sufficient to recalculate results.

```sh
python3 -B fonds.py
python3 -B comparer.py
python3 -B -m unittest -v test_ondes.py
```

[Control of the two original publications](methode.md#check-on-publications) using Poppler. The indicated ranges are reading sensitivities, without statistical validity. No raw synchronized series or measured openings are included in the calculations. No qualification threshold is set.
