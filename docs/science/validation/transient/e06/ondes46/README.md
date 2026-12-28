# E06 · Viscous and thermal losses on two air networks

**After two periods, the oscillations retain 49 to 58% of their amplitude in the calculation and 51 to 56% in the oscillogram readings.** The calculation accounts for radial diffusion of momentum and heat, successive reflections, and mode superposition. The four amplitude ratios fall within the reading ranges. Upon removing thermal diffusion, only one remains, with two extrema at the edge of the window.

On network II, selecting the previous cycle before the long bottom is sufficient to exit the reading range. The calculated period at this same bottom is slightly too short. These results support a physical explanation of damping for weak oscillations. **The [rupture rejection R21](../README.md) remains in force.** This autonomous calculation does not modify any law of the engine.

![Report of measured and calculated excursions on the two networks](amortissement.svg)

[Protocol before calculation](protocole.md) · [Calculated data](resultats.json) · [Reading and checking the original document](../ondes45/methode.md)

## Four paths on two setups

[Yoshioka and Morikawa, 1976, p. 219, figures 8 and 9](https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf#page=5) show an air expansion via membrane rupture, with pressure measured at the two closed ends P2 and P3. Three pipes of internal diameter 5 mm converge. The trunk and branch 3 are 15 cm long. Branch 2 extends from 15 cm (I) to 30 cm (II). The [extrema coordinates](../ondes45/fonds.py) and [engine windows](../ondes45/moteur/protocole.md) are reapplied. The choice of cycles comes from the number of visible oscillations. A reliable temporal origin and synchronized measurement of opening are missing. Previous recordings and deviations were known before the recalculation.

| Path | Period read in ms and range | Calculated period in ms | Measured excursions in mmCE | Calculated excursions in mmCE |
| --- | ---: | ---: | ---: | ---: |
| I P2 | 4.77 [4.44 to 5.10] | 4.85 | 114, 88, 63 | 131, 101, 76 |
| I P3 | 4.77 [4.44 to 5.10] | 4.85 | 118, 87, 66 | 131, 101, 76 |
| II P2 | 6.13 [5.80 to 6.48] | 5.78 | 175, 131, 91 | 192, 161, 94 |
| II P3 | 5.88 [5.54 to 6.22] | 5.97 | 115, 95, 59 | 137, 89, 70 |

The period is the average of the two intervals between troughs. At II P2, the calculated intervals are 6.16 and 5.40 ms, averaging 5.783 ms, which is 0.013 ms below the unrounded lower bound of 5.797 ms. At II P3, the second peak and the last trough fall exactly on the window boundaries. Thus, the period and the resulting ratio are fragile. The ranges describe sensitivity to pixels, without statistical significance.

For the nominal step of −100 mm of water column, the first four excursions retained exceed the central readings by 13.8 to 21.5 mmCE. The effective value of the step is not provided for each trace. The ratio of last to first excursion removes this factor in the linear model. It may change due to wave superposition, even in a lossless model with constant energy.

## Damping sensitivity

Each number below is a percentage. The [two engine calculations](../ondes45/moteur/README.md) use 32 cells per 15 cm. The "viscous" column retains only the steady-state viscous diffusion. The last three include both diffusions.

| Path | Reading and range | Frictionless engine | Darcy engine | Viscous | Step input | Ramp | Step input, advanced cycle |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| I P2 | 55.0 [44.0 to 67.8] | 102.9 | 94.6 | 69.8 | 57.6 | 57.3 | 58.3 |
| I P3 | 56.0 [45.1 to 68.5] | 102.9 | 94.6 | 69.8 | 57.6 | 57.3 | 58.3 |
| II P2 | 51.7 [44.7 to 59.4] | 113.3 | 101.3 | 63.2 | 48.7 | 48.9 | 64.3 |
| II P3 | 51.0 [41.3 to 62.2] | 77.0 | 69.1 | 61.7 | 51.1 | 49.9 | 51.2 |

The ramp duration L/c = 0.437 ms represents a travel time along the trunk. This physical choice is used to test high-frequency content without estimating membrane motion. The ratios change by less than 1.2 points. The periods shift to 4.76 ms on I, 5.88 and 5.95 ms on II. On I, the last two troughs reach the bounds. On II P3, both extrema at the boundary remain for the ramp and viscous diffusion alone.

Advancing the three windows by one cycle mainly modifies the ratio on II P2 (+15.6 points). The first peak window on II contains the rest. On II P3, the first trough and the third peak of this selection reach the boundaries. The detailed results preserve each signal indication.

The [single-mode with thin boundary layers](../ondes45/methode.md) yielded 58% on I and 54% on II. The gap between the two II baselines appears when computing the extrema of the composite signal. The engine laws, discretization, and substitute gas also differ from this calculation. Thermal contribution can only be isolated by comparing the two variants of the same line model.

## Return calculations

The [equations 1 to 4 by Bilbao and Harrison, JASA 140, 2016, p. 729](https://www.pure.ed.ac.uk/ws/files/28265223/passive_domain_bilbao.pdf#page=3) describe the circular lines of Zwikker and Kosten. We reuse the coefficients with boundaries appropriate to the setup. Rigid isothermal wall, zero velocity at the wall, air initially at rest. The assumptions remain c = 343 m/s, γ = 1.4, ν = 15 mm²/s, Pr = 0.71. With Laplace's s, radius a, perturbed pressure p, and reduced mean velocity U = ρ c u, both variables are expressed in Pa. The reduced coefficients Z and Y are expressed in m⁻¹.

```text
q = s a²/ν                    F(q) = 2 I₁(√q) / [√q I₀(√q)]
Z = (s/c) / [1 − F(q)]        Y = (s/c) [1 + (γ − 1) F(Pr q)]
dp/dx = −Z U                  dU/dx = −Y p
g = √(ZY)                     Re(g) ≥ 0
```

The [continued fraction NIST DLMF 10.33.1](https://dlmf.nist.gov/10.33.E1) gives F = 2 / (2 + q / (4 + q / (6 + …))). It is truncated after 20 + ⌈9 √√|q|⌉ levels. Tests double the depth on a sample and compare against the full series for small arguments. As s → 0, F = 1 − q/8 + O(q²). We recover Z → 8ν/(a²c) for Poiseuille and Y/s → γ/c for isothermal compression. Removing the sole term involving F(Pr q) in Y isolates the thermal contribution at fixed wave speed.

When |q| ≤ 1, the subtraction 1 − F loses significant digits near zero. At s = 10⁻¹⁴ s⁻¹, the direct formula overestimated Z by 17.3 % in double precision. At 10⁻¹⁶ s⁻¹, its denominator vanished. With D = 4 + q / (6 + …), the code cancels q before evaluation and uses Z = ν (2D + q)/(a²c), including at s = 0. The expansion begins with 2D + q = 8 + 4q/3 + O(q²). Tests check this limit on the real and imaginary axes and agreement between the two forms at the transition. The contours used for the oscillograms remain in |q| > 1.

Let L = 15 cm, m = 1 or 2, h = gL. A rigid bottom imposes U = 0. Moving upward along the arm of length dL, the pressure at the node equals the bottom pressure multiplied by cosh(dh). The outgoing reduced velocity is (g/Z) tanh(dh) times the node pressure. Since the cross-sections are equal, continuity of flow yields, with B = tanh(mh) + tanh(h).

```text
p_nœud / p_entrée = 1 / [cosh(h) + B sinh(h)]
p₂ = p_nœud / cosh(mh)          p₃ = p_nœud / cosh(h)
```

The static gain is 1 at both bottoms. Without losses, the first step at the bottom is 4/3 of the step input, resulting from a transmission of 2/3 at the node and doubling at the rigid bottom. The test verifies this level between the direct arrival and the first return after.

### Power and convergence

Under sinusoidal excitation, the derivative of Re(p U*) is −Re(Z)|U|² − Re(Y)|p|². The powers cancel at the ends and compensate at the node. The two losses are integrated separately using Simpson's rule over 512 intervals per pipe, and their sum is compared to the input power. The archived values in Pa² are multiplied by S/(2ρc) to obtain watts, with S being the cross-sectional area and a peak amplitude of 1 Pa at the inlet. At the fundamental frequencies with no losses (224 and 174 Hz), and then at 1 and 5 kHz, the twelve balances yield a positive absorbed power and a relative deficiency below 2.4 10⁻⁹ ×. The thermal share amounts to 28 at 32 % in the six balances where it is active. These proportions refer to harmonic regimes and do not measure the heat exchanged during the test.

For a step input, p_entrée = −980.665/s. For a ramp input, the expression is multiplied by (1 − exp(−sL/c))/(sL/c). Inversion samples s = σ + 2πik/D with D = 128 ms and σ = 128 s⁻¹. The positive-sign Fourier synthesis is multiplied by exp(σt)/D. Nyquist is excluded, and truncation is damped by exp(−20 (2k/N)⁴) as specified in the protocol. The digital bandwidth increases with N. This procedure may leave a small oscillation before a front, but it does not serve to date the first arrival.

Grids with 8,192, 16,384, and 32,768 points yield time steps of 15.625, 7.8125, and 3.90625 µs, respectively. Across all paths and variants, the mean absolute deviations at common times up to 56 L/c remain below 0.96 Pa and then 0.33 Pa. Between the two fine grids, the period changes by at most 0.004 ms and the ratio by less than 0.12 point. On the fine grid with σ = 160 s⁻¹, the mean deviations at the initial contour remain below 0.00011 Pa. The numerical criteria are satisfied, including for extremal values at boundaries, although the choice of these remains uncertain.

## Scope

Rigid pipes, plane waves, and constant properties describe small perturbations. The ideal step also includes frequencies for which the wavelength is no longer much larger than the diameter. A volumeless node ignores local geometry. The actual rise, sensor response, and wall temperature remain unknown. Agreement on ratios validates neither the front nor the absolute amplitudes. A strong expansion with convection, throttling, two open valves, or phase change would require an independent model and experiment with synchronized pressures, temperatures, and valve openings across branches.

## Export pressure time series

From this folder, using Python 3.10 or later with its standard library, specify a new output directory. The [program](exporter.py) refuses to overwrite an existing path.

```sh
python3 -B exporter.py series
```

`series/ondes46-I.csv` and `series/ondes46-II.csv` each provide the two ends of the indicated setup. For a spreadsheet, import using UTF-8 encoding with comma separator and US English decimal point. In Python, use `csv.DictReader` with `encoding="utf-8"` and `newline=""` at file opening.

| Columns | Quantity |
| --- | --- |
| `montage`, `temps_s` | Network I or II and elapsed time since command start in seconds |
| `dp2_visqueux_pa`, `dp3_visqueux_pa` | Pressure variations at ends 2 and 3 in Pa, step and viscous diffusion only |
| `dp2_complet_pa`, `dp3_complet_pa` | Same step with both diffusions |
| `dp2_rampe_pa`, `dp3_rampe_pa` | Ramp of duration L/c with both diffusions |

Pressures are signed deviations from the initial equilibrium. A drop yields a negative value. The 6,270 time steps from 0 to 0,02448828125 s at intervals of 0,00000390625 s correspond to the main grid samples (N = 32,768, σ = 128 s⁻¹) up to 56 L/c. Values are exported without repositioning the first point or removing small numerical oscillations before the front. CSV files contain only benchmark calculations, without raw measurements or engine trajectory. The [replay test](test_exporter.py) retrieves the troughs, periods, excursions, ratios, and edges archived for both cycle choices.

## Replay

From this folder, Python 3.10 or later, standard library. The [test](test_lignes.py) re-computes and compares the archive to six significant digits with rounding tolerance. The graph also reads [the Darcy archive](../ondes45/moteur/visqueux.json).

```sh
set -eu
d=$(mktemp -d)
python3 -B -m unittest -v test_lignes.py test_exporter.py
python3 -B etude46.py > "$d/resultats.json"
python3 -B graphique.py > "$d/amortissement.svg"
cmp amortissement.svg "$d/amortissement.svg"
```

[Model and inversion](lignes.py) · [Data filtering](etude46.py) · [Figure](graphique.py)

In the archive, the four meshes of each channel follow the protocol order, with the third calculation being the primary one. The discrepancies compare consecutive calculations. The triplet reading bounds define the lower and upper limits surrounding the central value for the period and ratio. The `bords` field indicates the phases in period units without losses.
