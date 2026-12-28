# R21 · Reflection waves on five air networks

**On the asymmetric expansion network, three intervals between troughs on four exits fall outside the read ranges.** Two independent calculations locate the troughs at the same times. The average period masks part of the disagreement.

On another benchmark, the pressure difference between two crosses allows tracking the return of the short branch in the four tubes. With the thermoviscous correction and the assumed diameter of 10 mm, **this return arrives too late and too weak at the sensor of the short branch**. Nevertheless, the deviation from the late dotted lines decreases across the eleven paths of the tee and the two crosses.

[Protocol and correction of alignment](protocole.md) · [Calculation](trajets.py) · [Tests](test_retours.py) · [Replay](#replay)

This autonomous acoustic benchmark modifies no law of GazFlow. Low-suppression air tests neither reproduce a sonic discharge nor two rupture lips. The [rejection R21](../README.md) remains in force.

[Corrected Exercise](exercice.md) · Decide based on the available sensors before and after the first echo.

## Expansion by membrane, two closed ends

[Yoshioka and Morikawa, 1976, § 4.5, figures 8 and 9, p. 219](https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf#page=5) publish two oscillograms with 5 ms per division. The three tubes measure 15 cm in length on I. On II, the arm 2 only doubles in length. We have rechecked the figures on the original and reconstructed the [coordinates and margins](../ondes45/methode.md) and the [comparison cycles](../ondes46/README.md). At the inlet of the trunk, the nominal step of −980.665 Pa generates two series of expansions and compressions at the ends P2 and P3. Diameter of 5 mm and wave speed of 343 m/s.

The following values give **each successive interval in ms**, with the reading sensitivity range in brackets. For two troughs x pixels apart on a grid spanning w pixels over three divisions, the interval is 15 x/w. The bounds shift x by ±10 and w by ∓4 pixels.

| Network and bottom | First interval read | Computation | Second interval read | Computation |
| --- | ---: | ---: | ---: | ---: |
| I P2 | 4.74 [4.16 to 5.33] | 5.26 | 4.79 [4.21 to 5.39] | 4.44 |
| I P3 | 4.69 [4.11 to 5.28] | 5.26 | 4.84 [4.26 to 5.44] | 4.44 |
| II P2 | 6.19 [5.59 to 6.79] | 6.16 | 6.08 [5.49 to 6.69] | **5.40** |
| II P3 | 5.93 [5.34 to 6.53] | **5.29** | 5.82 [5.24 to 6.43] | **6.64** |

At II P3, the calculated mean of 5.97 ms lies within its reading range, while both intervals deviate with opposite signs. The last dip falls at the edge of the window. After this observation, expanding each search window by half a cycle to a full cycle around the same theoretical instant shifts this single dip from 21.570 to 21.969 ms. The last interval then reaches **7.04 ms**, even longer. Secondary minima may complicate cycle identification.

If the grid is synchronized for both channels, the time of the P3 dip can also be read relative to that of P2. A common vertical reference is taken as origin, accounting for its slope via the abscissas of each channel. On I, all three bands include the calculated zero shift. On II, the calculated shifts are +0.43, −0.44, and +0.80 ms. Only the second falls outside its range of −0.36 to +1.08 ms. The third would reach +1.20 ms in the expanded window, above the upper bound of +0.83 ms. These discrepancies depend on the choice of dips and the assumption of synchronism. They do not allow dating of the opening.

The [independent calculation](detente.py) uses the damped steps below. The [Laplace inversion in ondes46](../ondes46/lignes.py) solves the full radial diffusion problem. Across 6 270 timestamps spaced 3.90625 µs apart, their mean absolute differences are 9.69 Pa on I and 12.32 and 8.53 Pa on II P2 and II P3. The twelve troughs coincide within one sample, including in wider windows. Halving the time step in the path-based calculation shifts the troughs by less than one original time step. The last-to-first excursion ratios are 59.0 %, 50.3 % and 52.7 %, compared with 57.6 %, 48.7 % and 51.1 % for full diffusion. These numerical comparisons share the same inlet and wall assumptions.

## Compression followed by reflected expansions, one tee and two crosses

[William-Louis, Ould-El-Hadrami and Tournier, 1998, §4 and Figures 5 to 7, pp. 52–55](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=4) specify an initial difference of 15 kPa and a sampling rate of 100 kHz. The schematics, lengths, positions, end types, and legends have been verified against the PDF. The calculation assumptions of [te46](../te46/README.md) adopt the states from [Daude et al., §3.9, Tables 9 and 10](https://www.researchgate.net/publication/333853274_A_Finite-Volume_method_for_compressible_non-equilibrium_two-phase_flows_in_networks_of_elastic_pipelines_using_the_Baer-Nunziato_model). The common wave speed is 337.37 m/s. The 10 mm diameter comes from numerical reconstruction. We have not established its experimental value.

### Echo from the short arm

The difference **closed cross minus open cross** eliminates the common signal originating from the chamber in the calculations. The other ends have not yet had time to respond. At tube 4, 0.43 m from the joint, the first difference travels 3.10 + 2 × 0.845 − 0.43 m from the membrane. It equals twice the transmitted jump of 3.75 kPa. On the three other tubes, the path is 3.10 + 2 × 0.845 m plus the distance from the sensor to the joint. The retransmission at the node halves the difference.

The passage is dated at half the ideal contrast, and the amplitude is read at 0.8 to 1.5 ms after geometric arrival. The graphical intervals combine the extremes of the **two lines, published calculation and experiment**, with a margin of two pixels. The time bounds indicate the first possible and first certain passage on this envelope, at a step of 0.01 ms. No realignment exists between the two figures.

| Pipe | Graphical passage (ms) | Ideal (ms) | 10 mm (ms) | Graphical range (kPa) | Ideal (kPa) | 10 mm (kPa) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 15.46 to 16.16 | 15.62 | 15.97 | 2.41 to 4.78 | 3.75 | 2.46 to 2.79 |
| 2 | 15.67 to 16.64 | 15.74 | 16.10 | 1.84 to 4.96 | 3.75 | 2.45 to 2.79 |
| 3 | 15.57 to 16.16 | 15.62 | 15.97 | 2.60 to 4.86 | 3.75 | 2.46 to 2.79 |
| 4 | 12.68 to 13.07 | 12.92 | **13.16** | 5.98 to 9.85 | 7.50 | **5.34 to 5.91** |

In pipe 4, the disagreement of 0.09 ms and 77 Pa between nearby nodes disappears with a margin of three pixels. With a single pixel, the ideal times of pipes 1 to 3 precede their range of 0.01 to 0.04 ms. Doubling the assumed diameter yields 12.98 ms and 6.40 to 6.70 kPa in pipe 4. These sensitivities prevent identification of the benchmark dissipation. The difference between two runs may also contain a trigger delay, an initial pressure offset, or a valve opening offset.

### Experimental marks after several iterations

The [842 detached marks](lectures.csv) between 20 and 65 ms are distributed across eleven paths, excluding the chamber sensor. The [reader](lire.py) uses the original mask with the [te46 frames](../te46/lire_te.py). It verifies that the solid line crosses the zone and retains isolated components with eight neighbors. These are compatible with fragments of the experimental dashed line. The superposition mostly masks the regions close to the published calculation. It is neither 842 independent samples nor a uniform weighting of times or paths.

Each cell reports in Pa **the mean absolute difference at the centers of the boxes, followed by the mean distance between intervals**. To calculate the distance, expand each box by two pixels along both axes, then bound the prediction over the entire interval by summing the minima and maxima of each step. The bounds can be wide. Overlap gives a distance of zero, with agreement of the curve still unverified.

| Marks | Without losses | Boundary layer 10 mm | Sensitivity 20 mm |
| --- | ---: | ---: | ---: |
| 20 to less than 40 ms, 376 | 1 476 / 854 | 777 / 314 | 647 / 187 |
| 40 to 65 ms, 466 | 1 861 / 1 136 | 869 / 338 | 717 / 180 |
| Total, 842 | 1 689 / 1 010 | 828 / 327 | 686 / 183 |
| Ensemble at 330 m/s | 1 000 / 403 | 1 183 / 659 | 901 / 378 |
| Ensemble at 355 m/s | 2 609 / 1 921 | 1 352 / 795 | 1 848 / 1 211 |

At nominal speed, transitioning from ideal to 10 mm reduces the central deviation on each of the eleven paths. At 330 m/s, the overall ranking reverses. Phase, damping, joint size, and valve opening may act together. No diameter or speed is derived from the traces.

## Calculation by paths

At the compact junction of n pipes of identical cross-section and impedance, the incident pressure waves aᵢ generate outgoing waves bᵢ = 2 Σaⱼ/n − aᵢ. The junction conserves flow rate and the sum of the squared amplitudes. A rigid end reflects +1 times the jump and imposes a pressure −1 times. Each wave passes back to the sensor and then returns to the junction. The integer distances in mm and rational amplitudes allow exact grouping of simultaneous arrivals, without temporal meshing.

For expansion, inject the step only once at the inlet. For the shock tube, linearize around a common state. The chamber, initially 530 mm long and at +15 kPa, generates +7 500 Pa then −7 500 Pa at a 1 060 mm travel interval after reflection of the expansion at the rigid end. The first front travels 3 100 mm to the node. Subsequent echoes recover a full upstream pipe of 3 630 mm length. The membrane vanishes instantaneously. The calculation neglects contact, convection, and shock speed.

For the dissipative variant, reuse the [thin boundary layer development](../ondes45/methode.md#exploratory-thermoviscous-variant). In SI units, for a path duration τ and a Laplace variable s,

```text
β = 2 √ν [1 + (γ − 1)/√Pr] / D
H(s) = exp[−τ (s + β √s)]
p(t) = A erfc[β τ / (2 √(t − τ))]   pour t > τ, nul avant
```

The last line inverts A H(s)/s. The propagation factors in cascade multiply, and their durations add. The same impedance factor across all branches simplifies at the junction. With ν = 15 × 10⁻⁶ m²/s, Pr = 0.71 and γ = 1.4, the correction delays mid-height passages and rounds the fronts. This asymptotic approximation loses validity at low frequencies. It ignores local geometry, end radiation, nonlinearities, and sensor responses.

In independent control, tests directly solve the system in the Laplace domain. For rᵢ equal to the end coefficient multiplied by H over a round-trip, aᵢ = rᵢ bᵢ + sourceᵢ. Solving this relation with common pressure and Σ(aᵢ − bᵢ) = 0 recovers the sum of path lengths at eleven sensors with an error of less than 10⁻¹⁰ relative for two complex values of s.

## Replay

Since this directory, Python 3.10 or later and standard library. Path calculation is autonomous. Comparators reuse alignments, measurements, windows, and frequency solutions from neighboring benchmarks.

```sh
set -eu
d=$(mktemp -d)
python3 -B -m unittest -v test_retours.py
python3 -B trajets.py > "$d/fronts.csv"
python3 -B detente.py
python3 -B comparer.py

# Relecture facultative du PDF original avec curl et Poppler.
curl -fLsS 'https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf' -o "$d/article.pdf"
python3 -B lire.py "$d/article.pdf" > "$d/lectures.csv"
cmp lectures.csv "$d/lectures.csv"
```

The fronts file provides the ideal jumps and relative pressures after each jump up to 70 ms. In the recordings, coordinates are in pixels from the top-left corner. The lines `colonne` describe the early envelope and the lines `marque` describe the late boxes. [Control of the second PDF and mesh](../ondes45/methode.md#check-on-publications).
