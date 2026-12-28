# R21 · First compression on a tee and two crosses

**The first jump does not distinguish between the two models.** For the eight outlet branches and three upstream controls, the acoustic predictions and those from a Riemann calculation fall within the envelope of the published traces. This envelope includes both the measured and the authors' simulated data. Only four markers stand out among the eleven windows. They locally deviate from both plateau models.

**The sign of pressure after the first return distinguishes the two cross-connections.** At the sensor of the short arm, all traces drop below the initial level at open end and remain above at closed end within the retained late window. The chamber may also contribute to this signal. One cannot deduce a reflection coefficient.

[Protocol before output reading](protocole.md) · [Complement after inspection](complement.md) · [Coordinates and bounds](lectures.csv)

## Experiment and initial conditions

[William-Louis, Ould-El-Hadrami and Tournier, 1998](https://doi.org/10.1243/0954406981521033) rupture a membrane in a shock tube connected to two or three other pipes. [§ 4, p. 55](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=7) specifies an initial pressure difference of 15 kPa and a sampling rate of 100 kHz. The high- and low-pressure chambers measure 0.53 and 3.10 m, respectively. The lateral tube 2 measures 2.595 m, the tube 3 extending from tube 1 measures 1.725 m, and the additional tube 4 measures 0.845 m. All cross-sections are equal.

Figures [5, p. 52](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=4), [6, p. 53](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=5), and [7, p. 54](https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf#page=6) place the sensors for tubes 1 to 4 at 0.48 m upstream and at 0.52, 0.48, and 0.43 m downstream of the junction. The additional sensor in the chamber is excluded. Dashed lines indicate the experiment and solid lines the published calculation.

[Daude, Berry and Galon, 2019, manuscript p. 27, § 3.9, tables 9 and 10](https://www.researchgate.net/publication/333853274_A_Finite-Volume_method_for_compressible_non-equilibrium_two-phase_flows_in_networks_of_elastic_pipelines_using_the_Baer-Nunziato_model) reproduce the three experiments. From their computational conditions, the dominant equilibrium states at rest are retained at 115 and 100 kPa absolute for 1.4145 and 1.23 kg/m³, respectively. Their calculated diameter of 10 mm is not relevant here since the cross-sections simplify. These parameters complete the setup under assumptions. A single perfect gas is assumed, γ = 1.4, with identical initial temperature, no friction, and no thermal exchange. The initial wave speed c is 337.37 m/s. The 2019 restart provides no additional independent test.

## Compared pressures

Pressure variations relative to the initial low pressure in kPa. The bounds cover all traces within the window including the reading margin. The last column shows only the separated marks, with the same vertical margin. A dash indicates that no separation is possible.

| Figure and tube | Envelope of the traces | Acoustics | Riemann at the node | Isolated mark |
| --- | ---: | ---: | ---: | ---: |
| 5, tee, 1 | 6.03 to 8.69 | 7.50 | 7.20 | - |
| 5, tee, 2 | 3.79 to 6.16 | 5.00 | 4.75 | 5.40 to 6.16 |
| 5, tee, 3 | 3.91 to 6.07 | 5.00 | 4.75 | 5.32 to 5.88 |
| 6, open cross, 1 | 6.92 to 9.38 | 7.50 | 7.20 | - |
| 6, open cross, 2 | 3.07 to 4.78 | 3.75 | 3.55 | - |
| 6, open cross, 3 | 3.40 to 5.57 | 3.75 | 3.55 | 5.00 to 5.57 |
| 6, open cross, 4 | 2.68 to 4.66 | 3.75 | 3.55 | - |
| 7, closed cross, 1 | 5.91 to 8.75 | 7.50 | 7.20 | - |
| 7, closed cross, 2 | 2.64 to 4.34 | 3.75 | 3.55 | 2.64 to 3.40 |
| 7, closed cross, 3 | 2.88 to 4.87 | 3.75 | 3.55 | - |
| 7, closed cross, 4 | 2.92 to 4.43 | 3.75 | 3.55 | - |

The four marks are compatible with dashed segments. On the tee, they are above the two calculated values. On the open cross, one mark is above, and on the closed cross, another is below. The separation of a mark is easier the greater its deviation from the published calculation. This selection prevents an experimental average from being estimated. A shift of ±0.2 ms keeps both models within the eleven envelopes. The marks on tube 2 of the tee and tube 3 of the open cross disappear respectively when advancing and delaying the window. They are at the limit of readability.

The acoustic reference times from the membrane are 7.77, 10.73, 10.61, and 10.46 ms according to the tube. The jumps are read 0.8 to 2.0 ms later. The calculated incident shock speed is 347.63 m/s, so the real start of the plateau can be advanced relative to this reference. The windows remain fixed. The delayed window, shifted by +0.2 ms on the first plateau of the open tube 4, already includes the drop associated with the return. Upstream, the acoustic delay of the reflection at the joint (2.85 ms) is too close to the round-trip time in the chamber (3.14 ms) to isolate a reflected plateau using the same protocol.

### Additional information on the short branch

The acoustic return instant at tube 4 is t₄ = 12.92 ms. The following bounds in kPa still contain both overlapping traces. No independent mark emerges within the return windows.

| Tube 4 | First plateau | t₄ + 0.20 to 0.45 ms | t₄ + 1.20 to 2.00 ms |
| --- | ---: | ---: | ---: |
| Open cross | 2.68 to 4.66 | −2.21 to 0.52 | −4.19 to −3.06 |
| Closed cross | 2.92 to 4.43 | 4.91 to 6.79 | 2.64 to 4.62 |

The central windows indicate the expected drop at the open end and the rise at the closed end. On the closed setup, advancing or delaying the selection by 0.2 ms causes the first two bands to overlap. In the last window, even with these shifts, the bounds remain below −2.58 kPa on the open configuration and above +2.26 kPa on the closed configuration. The acoustic reflection from the chamber to this sensor is expected at 13.61 ms, and the boundary conditions at the other ends also change. This late contrast therefore does not measure solely the local effect of end 4.

## Autonomous model

In linearized acoustics around a common state, the incident jump A equals half the initial pressure difference. At a compact node with n identical exits, the common pressure and flow continuity impose the transmitted ratio T/A = 2/(n+1) and the reflected ratio R/A = (1−n)/(n+1). Both models predict a reflected depression.

The [second calculation](choc.py) uses two successive Riemann problems. The local relations derive from the [Euler equations for perfect gas](https://www.clawpack.org/riemann_book/html/Euler.html). For a shock bringing the gas from rest at (P, ρ) to pressure p, mass, momentum, and energy conservation in the shock frame yield its velocity V, the velocity u, and the density r behind the shock. Isentropic expansion from pressure b and speed a accelerates the gas by D.

```text
V(p)² = [(γ+1)p + (γ−1)P] / (2ρ)
u(p) = (p−P)/(ρV)                 r(p) = ρV/(V−u)
D(p,b,a) = 2a/(γ−1) [1−(p/b)^((γ−1)/(2γ))]
```

At the membrane, solving u(pᵢ) = D(pᵢ, P_haute, c) gives the state behind the incident shock: pᵢ, uᵢ, rᵢ. At the node, it is assumed that a reflected expansion occurs in this state, a shock in each outlet, and a common static pressure p. The values at the node inlet and in each outlet are

```text
uₑ = uᵢ + D(p,pᵢ,√(γpᵢ/rᵢ))      rₑ = rᵢ (p/pᵢ)^(1/γ)
uₛ = u(p)                         H = γp/[(γ−1)rₑ] + uₑ²/2
rₛ = γp / [(γ−1)(H − uₛ²/2)]      rₑ uₑ = n rₛ uₛ
```

The last equality fixes p by dichotomy between P and pᵢ. The gas exiting the node conserves total enthalpy H. A contact discontinuity separates its density rₛ from the density r(p) behind the transmitted shock at the same pressure and velocity. The density drop at the node under common pressure corresponds to an entropy increase. This closure treats the outlets symmetrically without predicting wall forces or the effects of angle.

The incident jump is of 7 200 Pa. With two or three outputs, T/A equals 0.6603 then 0.4929 and R/A equals −0.3397 then −0.5071. The relative flow rate and energy flow errors at the node remain below 1.2 × 10⁻¹⁴ for a deviation of 15 kPa. For 1 Pa, each jump recovers to the acoustic limit within better than 0.01 %. These numerical checks neither qualify the actual valve opening nor detect accidents. The benchmark does not simulate subsequent interactions and does not modify the solver. The [rejection R21](../README.md) remains.

## Reproduce

From this folder, Python 3.10 or later, standard library. The [comparator](confronter.py) uses the archived bounds. The [reader](lire_te.py) employs the native binary images extracted by Poppler, according to the mask of this edition. It converts the side frames from 0 to 70 ms and from +20 to −20 kPa. It expands the window by two pixels at each end and the pressure range by two pixels on each side, resulting in approximately 0.09 ms and 0.19 kPa. It rounds the bounds outward to the Pa. The results remain limited to graphical precision.

The marks are the eight-connected components touching the window without reaching the border of the expanded 20-column zone. The solid line crosses this zone. The CSV provides box coordinates in order: x minimum, y minimum, x maximum, y maximum. Indices start from zero at the top-left corner. No experimental sample is interpolated or assigned to a pixel of the publication.

```sh
set -eu
python3 -B choc.py
python3 -B confronter.py
python3 -B -m unittest -v test_te.py

# Contrôle facultatif des lectures sur le PDF original avec curl et Poppler.
d=$(mktemp -d)
curl -fLsS 'https://citeseerx.ist.psu.edu/document?doi=a42724f8f29fc02aa0b98d2c4d2379203ce62dd8&repid=rep1&type=pdf' -o "$d/article.pdf"
python3 -B lire_te.py "$d/article.pdf" > "$d/lectures.csv"
cmp lectures.csv "$d/lectures.csv"
```
