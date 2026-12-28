# Reading of oscillograms and acoustic model

## Two closed reservoirs

The [experimental setup, Fig. 2, and Figs. 8 and 9](https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf/-char/en#page=5) by M. Yoshioka and Y. Morikawa provide the configuration, lengths, and traces. Sections 3 and 4.5 indicate membrane rupture in rubber, a negative step, and null terminal volume ratios for both tests. The probes at the ends are assumed to represent rigid boundaries. Figure 9 shows P2 at the top and P3 at the bottom. The time per division is 5 ms. Each channel has its own 100 mm water column bar.

The [manual readings](fonds.py) are pixel coordinates of the grid below, origin at top-left. The center of the thick line is targeted. For each channel, two vertical lines spaced by three divisions are recorded, marking the two ends of the vertical bar, followed by the trough and the ordinate of the previous peak for each peak-trough pair. The average period equals 15 ms multiplied by the horizontal distance between the first and last troughs retained, divided by twice the width of three divisions. Each excursion is the peak-to-trough height normalized to the 100 mm water column bar. A displacement of ±5 pixels at each extremum and ±2 pixels at each reference gives the bounds through combination of extremes. The vertical scale vanishes in the ratio of excursions within the same channel. This reading test does not cover film deformation, calibration, or sensor details. No absolute pressure signs or start times are derived from these curves.

### Calculation of the first mode

The model is derived here from the linear wave equation without mean flow. The three pipes have the same diameter. A pressure is imposed at the inlet after opening, a zero velocity is set at the ends, pressure continuity and flow rate conservation are enforced at the node. The volume is neglected. With L = 0.15 m and θ = ωL/c, the lengths in units of L amount to 1, m, 1 with m = 1 then 2. The pressure at node is normalized to 1. For the abscissas x in units of L, the forms are

```text
tronc de l’entrée au nœud     φ(x) = sin(θx) / sin θ
bras du nœud au fond          φ(x) = cos(θ(d − x)) / cos(θd), d = m ou 1
```

The sum of the outgoing derivatives at the node is zero. It follows that cot θ = tan(mθ) + tan θ. The first root has a tangent of 1/√2 on interval I, √(2 − √3) on interval II. The period is 2πL/(cθ). It is assumed that c = 343 m/s. Between 330 and 355 m/s, it ranges from 4.64 to 4.31 ms on interval I, from 5.98 to 5.56 ms on interval II. These air speeds are sensitivity assumptions.

After a step change of −P, the initial deviation from the new equilibrium pressure is P in the pipes, with zero initial velocity. Its projection onto the first mode gives at the bottom an excursion of 2P φ(bottom) ∫φ dx / ∫φ² dx. The integrals are taken over the three pipes. Equal cross-sections cancel out. This calculation omits other modes that modify extrema, especially at the beginning. It does not reconstruct the expansion fronts nor the valve opening law.

### Exploratory thermoviscous variant

For a circular tube of diameter D with a thin boundary layer, we rederive [equation 2-58, p. 348](https://doc.comsol.com/6.3/doc/com.comsol.help.aco/AcousticsModuleUsersGuide.pdf#page=348). In the convention exp(iωt), the wavenumber is, to first order,

```text
k ≈ (ω/c) [1 + (1 − i) ε]
ε = √(2ν/ω) [1 + (γ − 1)/√Pr] / D
```

Since the characteristic impedance is identical on the three branches, the mode condition remains kL = θ. To first order, the complex frequency becomes ω₀ [1 − ε + iε], where ω₀ is the lossless frequency and ε is evaluated at ω₀. The corrected period is thus T₀(1 + ε). The ratio of the envelopes at two periods is estimated by exp(−4πε), neglecting second-order terms in the exponent. The viscous layer thickness √(2ν/ω₀) is approximately 0.15 to 0.17 mm for a radius of 2.5 mm. The wall assumptions and air properties are not experimental measurements. Setting γ = 1 in this single correction removes the thermal contribution to fixed speed.

## Junctions with positive impulse

The [figures 3 and 4, p. 5](https://mdpi-res.com/d_attachment/applsci/applsci-07-00480/article_deploy/applsci-07-00480.pdf#page=5) by A. J. Torregrosa, A. Broatch, L. M. García-Cuevas and M. Hernández (2017, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)) are the source of the [extracted and transformed coordinates](lectures.csv). The [appendix A, p. 19](https://mdpi-res.com/d_attachment/applsci/applsci-07-00480/article_deploy/applsci-07-00480.pdf#page=19) specifies that the incident wave is estimated by a separate test without junction. Subtracting this from the sum measured upstream can produce a residual at the front. The downstream sensors are located 0.15 m from the junction, then 15 m from the open ends. A single round trip over these 15 m takes approximately 87 ms, well beyond the 10 ms window retained around arrival.

[The reader](extraire.py) uses the embedded images before any scaling. Between 70 and 110 ms there are 579 horizontal pixels. A vertical interval of 45 pixels corresponds to 0.02 bar, i.e. 2 kPa. The median of the y-values of the colored pixels in a column is used to read each curve. Blue, red, green, and violet respectively denote the incident, reflected, and the two transmitted waves. Masked pixels are not interpolated. An empty column is ignored in medians and interrupts a sequence of crossings. A column does not necessarily correspond to an instrument sample.

[The calculation](comparer.py) takes the fronts at the first crossing held by the [protocol](protocole.md). On Y2 and Y3, isolated crossings on the reflected side appear more than 30 pixels before this front. The algorithm maintains the same treatment across the five trials. At each threshold, the sensitivity bounds independently shift the fronts of ±1 column and the amplitude medians by ±1 pixel in height. They do not account for the effects of one color masking another.

The common pressure p at the ideal node satisfies p = A + R = B = C. With equal impedances, the flow conservation yields A − R = B + C. Thus, R/A = −1/3 and B/A = C/A = 2/ 3. Local medians test these ratios assuming undistorted wave propagation. The ratio of medians does not represent a frequency transfer function.

If the front reaches the node at time t*, the incident and reflected times at a sensor located at distance h are t* − h/c and t* + h/c, respectively. Each transmitted time is t* + 0.15/c. Eliminating h yields a prediction of 0.437 ms at 343 m/s, and 0.423 to 0.455 ms for the expected sensitivity. This elimination assumes symmetric round-trip propagation and a common clock between trials. Neither the bench temperature nor the synchronization offsets are determined by this calculation.

## Check on publications

From the current directory, using curl, Poppler (read on 24.02.0) and Python. PDFs and layouts remain in a temporary folder. Fingerprints freeze the versions used. The last PNG file is manually re-read to verify the coordinates of Figure 9.

```sh
set -eu
d=$(mktemp -d)
curl -fLsS 'https://mdpi-res.com/d_attachment/applsci/applsci-07-00480/article_deploy/applsci-07-00480.pdf' -o "$d/impulsions.pdf"
python3 -B extraire.py "$d/impulsions.pdf" > "$d/lectures.csv"
cmp lectures.csv "$d/lectures.csv"
curl -fLsS 'https://www.jstage.jst.go.jp/article/sicetr1965/12/2/12_2_215/_pdf/-char/en' -o "$d/fonds.pdf"
echo "4f631551971d3af568074dc954b056debe95e39e02311d16cce7817edaf17741  $d/fonds.pdf" | sha256sum -c -
pdftoppm -png -f 5 -l 5 -r 590 -x 360 -y 3040 -W 1640 -H 560 "$d/fonds.pdf" "$d/figure"
echo "$d/figure-5.png"
```
