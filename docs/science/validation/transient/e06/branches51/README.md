# R21 · Can the delays be corrected by reducing the outlet cross-section?

**Reducing from 0.80 to 0.62 reverses the error at the small orifice.** The nine initially too-short delays are now too long. At the end of the last branch of 5.5 m, the calculated delay increases from 8.29 to 9.87 s, corresponding to approximately 9.32 s read on the figure. The first pressure drop at the outlet also becomes smaller than that observed near the orifice. Thus, the only tested modification does not resolve the discrepancy.

[Protocol before delay calculations](protocole.md) · [Trace of the 36 simulations](contraction.csv) · [Reference benchmark](../branches50/README.md) · [Calculation and controls](contraction.py)

## Why compare 0.80 and 0.62?

The contraction coefficient Cc multiplies the geometric cross-section of the orifice. The reference benchmark uses 0.80, as [Kage et al., 1993, p. 597](https://www.jstage.jst.go.jp/article/isfp1989/1993/2/1993_2_595/_pdf/-char/en#page=3). [Tanaka et al., 1986, p. 3182–3184, § 2.3 and 2.4, fig. 4, 6 and 7](https://www.jstage.jst.go.jp/article/kikaib1979/52/481/52_481_3181/_pdf/-char/en#page=3) adopt the theoretical value of 0.62 for straight tubes. They report a good agreement at N = 0.07. Their lengths and friction law differ from those of the [twenty-tap benchmark](../branches50/methode.md). Here, only Cc changes. Both values are computational assumptions. The authors of 1993 reanalyze the 1988 experiments, without new flow rate measurements.

The interpretation of 591 kPa as absolute pressure is strongly supported by the 1986 pressure reports and the two calculations associating 591 kPa with 101 kPa atmospheric pressure. The 17% drop then amounts to 100.47 kPa and the threshold to 490.53 kPa. The [experimental report of 1988, p. 1603 and 1604, § 2 and 3.3](https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en#page=2) indicates the initial pressure and the drop ratio. It does not explicitly specify the sensor reference or the initial temperature. The 288 K values come from numerical studies.

## Delay at the small orifice of 7.4 mm

The table provides times in seconds over 880 mesh cells of the trunk. The [readings](../branches50/lectures.csv) refer to the first passage at 83% of the initial pressure. The reading margin is ±0.20 s. Y is the length of each branch, with Y = 0 for the right reference.

| Y (m) | Take | Reading | Cc = 0.80 | Cc = 0.62 |
|---:|---:|---:|---:|---:|
| 0 | 3 | 6.09 | 5.05 | 6.64 |
| 0 | 4 | 7.13 | 6.15 | 7.51 |
| 0 | 5 | 7.54 | 6.56 | 7.84 |
| 0 | 6 | 7.51 | 6.63 | 7.89 |
| 1.5 | 6 | 7.55 | 7.08 | 8.43 |
| 5.5 | 3 | 7.40 | 6.32 | 8.31 |
| 5.5 | 4 | 8.92 | 7.69 | 9.39 |
| 5.5 | 5 | 9.32 | 8.20 | 9.80 |
| 5.5 | 6 | 9.32 | 8.29 | 9.87 |

Eight of the nine absolute errors decrease. With Y = 1.5 m at tap 6, the error increases from 0.47 to 0.88 s. The additional delay of long branches relative to the reference remains within the range, 1.98 s versus 1.80 ± 0.40 s as measured. The subtraction masks two late passages.

## Transfer to other openings and numerical check

On the fifteen other dates, three absolute errors decrease and twelve increase. The three discrepancies at 0.62 are late. At N = 0.40, they concern tap 3 with long branches (+0.225 s) and tap 6 with 1.5 m branches (+0.240 s). In full section, only this latter tap with 1.5 m branches falls outside the range (+0.213 s). The decisions use values before rounding.

In total, **12 out of 24 dates** are within the 0.62 range, compared to 13 at 0.80. The two series show 7 agreements out of 12 at take-off 6 and 5 out of 12 at intermediate takes at 0.62. No missing transitions occur. The four time delays differences between long branches and the reference case at take-off 6 remain within ±0.40 s bands.

The maximum difference between successive grids decreases from 0.080 to 0.043 s, below the final reference of 0.05 s. **A decision changes** in the middle section at Y = 1.5 m at take-off 6. The delay increases from 0.174 s at 440 cells to 0.213 s at 880 cells. This case remains sensitive to mesh resolution. Nine disagreements at the small orifice persist across the three grids. The CFL remains below 0.338, and relative mass and energy balance errors remain under 10⁻¹⁴ for the network and for the branches. These checks pertain to the computation.

## The first wave front provides another indicator.

On [Figure 5 of 1988, p. 1604](https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en#page=3), the first marks to the left show the relative pressure drop caused by the incident wave at take-off 1, at 0.20 m from the outlet. Open and filled circles partially overlap. The envelope combines the right pipe and the 5.5 m branches. The calculation refers to the static pressure in the trunk just before the contraction at the moment of valve opening.

| N | Reading at take-off 1. | Outlet at Cc = 0.80. | Outlet at Cc = 0.62. |
|---:|---:|---:|---:|
| 0.07 | 4.18 to 5.16 % | 4.54 % | 3.54 % |
| 0.40 | 23.06 to 28.12 % | 22.76 % | 18.07 % |

At 0.62, the model gives a weaker wave than both bands. At 0.80, the small orifice remains within the band. The largest value is just below and enters the band if the reading is expanded from 12 to 16 pixels. This change does not affect any other classification in this table. The ideal outlet calculation ignores the path to the sensor, the device travel time, and instrumental response. It cannot determine the actual flow rate.

The [exit law](../branches50/methode.md) simplifies to the initial state. For β = Cc (d/D)², solve M [6/(5 + M²)]³ = β on [0.1]. The pressure ratio P/p₀ equals [5/(5 + M)]⁷. Verify that the total pressure P (1 + M²/5)^(7/2) reaches at least 101 × 1.2^(7/2) kPa, the sonic condition. The displayed drop equals 1 − P/p₀.

To recover the marks, reprocess the PDF and the fingerprint of the [reading method](../branches50/methode.md) with this framing.

```sh
pdftoppm -scale-to 4500 -f 3 -l 3 -x 1740 -y 2000 -W 1200 -H 975 -png "$d/1988.pdf" "$d/fig5"
```

Near x = 189 pixels, the graduations 0.5, 0.05, and 0.005 are located at y ≈ 86, 446, and 806 pixels from the top. The estimated centers, reference case then long arms, are 462 and 453 for N = 0.07, 195 and 188 for N = 0.40. Take the expanded extremes by 12 pixels and convert using 0.5 × 10^((86 − y)/360). This range describes the graphical reading.

## What measurements would allow distinguishing between the causes?

On another straight tube, [Tanaka and Hasegawa, 1986, p. 773–776, fig. 2, 3 and 8](https://www.jstage.jst.go.jp/article/kikaib1979/52/474/52_474_772/_pdf/-char/en#page=2) decompose the delay near the bottom. At small opening, the drop after the passage of waves occupies most of this delay. The useful portion of the 1988 setup would be to separately compare this first jump and the slope that follows, with the opening course, the rejected flow rate, and the synchronized gas and wall temperatures.

A distinct thermal reference case exists. [Kagawa et al., 1992, p. 658–660, fig. 3 to 5 and 7](https://www.jstage.jst.go.jp/article/sicetr1965/28/6/28_6_655/_pdf/-char/en#page=4) present three pressures and four temperature variations at discharge from 591.9 to 101.4 kPa. Acquisition at 1 ms intervals, chamber volume of 196 cm³, tube length of 8.9 m with internal diameter 4 mm, effective cross-sectional restriction of 1.8 mm² at 0.25 m from the chamber. The authors report drops of approximately 70 K in the chamber, 40 K just before the restriction, and 10 K after. This branch-free experiment allows examining local heat exchange. Its geometry prevents direct transfer of these values to the 443.2 m network.

**The rejection R21 remains necessary.** This moderate-pressure air bench neither qualifies a two-lip rupture nor a network motor.

## Replay

Rapid controls require Python 3 standard, the trace of this campaign, and the adjacent folder `branches50`.

```sh
python3 -B -m unittest -v test_contraction.py
python3 -B contraction.py
```

Scientific replay requires G++ with C++17 (here G++ 12.2.0). [The preparer](preparer.py) verifies the fingerprint of the [source bench](../branches50/banc.cpp) and produces a working copy with Cc = 0.62 and column Cc. Measurements are read only after computation. The replay test compares all columns against preserved values with a relative tolerance of 10⁻⁸ or an absolute tolerance of 10⁻¹⁰.

```sh
set -eu
d=$(mktemp -d)
python3 -B preparer.py > "$d/banc.cpp"
g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O3 -ffp-contract=off "$d/banc.cpp" -o "$d/banc"
"$d/banc" > "$d/contraction.csv"
REJEU_CC="$d/contraction.csv" python3 -B -m unittest -v test_contraction.py
python3 -B contraction.py "$d/contraction.csv"
```
