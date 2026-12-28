# R21 · Air discharge onto twenty closed branches

**The delay surplus due to 5.5 m branches is better reproduced than the delays themselves.** At the smallest opening, the calculation places the pressure drop at 17% at 8.29 s at the end of the last branch, compared to approximately 9.32 s on the experimental curve. The reference case without branches also arrives too early. Subtracting the reference case time thus masks a significant portion of the error.

[Sensitivity to contraction](../branches51/README.md) · [Thermal sensitivity](thermique.md) · Maintaining the wall at 288 K reverses the sign of the deviation at the small orifice.

[Pre-computation protocol](protocole.md) · [Measurements and methodology](methode.md) · [Mark coordinates](lectures.csv) · [Trace of 36 calculations](trace.csv) · [Replay](#replay)

[Hasegawa, Kawaguchi and Tanaka, 1988, figs. 1, 7 and 8](https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en#page=2) discharged compressed air to the atmosphere from a pipe closed at the other end. On the 443.2 m line, twenty takeoffs connect the trunk to branches of equal length. An arrangement without branches serves as the reference. The initial pressure is 591 kPa, taken as absolute. The [standalone calculation](banc.cpp) solves the Euler equations with friction and an adiabatic wall. The orifice opens instantaneously.

## Delay at the end of the last branch

Point 6 is located at 432.1 m from the outlet along the trunk, then at distance Y from the tee. Each pair provides in seconds **reading / calculation**, over 880 cells of the trunk. N is the nominal area ratio of the orifice to the pipe. The last column compares delays with Y = 5.5 m and Y = 0 on the same opening.

| N | Without branches | Y = 1.5 m | Y = 5.5 m | Delay due to 5.5 m arms |
|---:|---:|---:|---:|---:|
| 0.07 | 7.51 / 6.63 | 7.55 / 7.08 | 9.32 / 8.29 | 1.80 / 1.66 |
| 0.24 | 4.34 / 4.30 | 4.64 / 4.59 | 5.71 / 5.36 | 1.37 / 1.06 |
| 0.40 | 4.05 / 4.06 | 4.19 / 4.33 | 5.08 / 5.06 | 1.03 / 1.00 |
| 1.00 | 3.87 / 3.93 | 4.00 / 4.19 | 4.84 / 4.89 | 0.97 / 0.96 |

The four delays caused by long arms are positive and consistent with the measured differences of ±0.40 s. However, only **8 out of 12 delays** fall within the ±0.20 s range. The delays at N = 0.07 and at N = 0.24 with Y = 5.5 m are too early. The small orifice results in a 1.03 s discrepancy with long arms, compared to 0.89 s without arms. On all three meshes, a discrepancy of about one second persists even without junctions. Correcting this solely via a tee law would therefore leave the reference case invalid.

## Where does the discrepancy appear?

Figure 7 allows examination of three additional positions, with the same reading convention and units.

| N | Y (m) | Take 3 at 99.8 m | Take 4 at 210.6 m | Take 5 at 321.3 m |
|---:|---:|---:|---:|---:|
| 0.07 | 0 | 6.09 / 5.05 | 7.13 / 6.15 | 7.54 / 6.56 |
| 0.07 | 5.5 | 7.40 / 6.32 | 8.92 / 7.69 | 9.32 / 8.20 |
| 0.40 | 0 | 1.14 / 1.19 | 3.09 / 3.06 | 3.97 / 3.91 |
| 0.40 | 5.5 | 1.46 / 1.53 | 3.82 / 3.82 | 5.08 / 4.87 |

On these twelve additional times, **five** fall within the acceptable range. The six times for the small orifice are too short, ranging from 0.98 to 1.23 s. The seventh disagreement occurs at take 5 with N = 0.40 and Y = 5.5 m. In total, **13 out of 24** times are within the range, and **11 are too early**. All times have been reached. The two series thus fail the pre-calculated criterion.

The decision uses values before rounding. An exploratory check shifts each mark one pixel upward and then downward. Two decisions are sensitive to this variation: the last disagreement at take 5 (error of 0.202 s) and the agreement at take 6 for N = 1 and Y = 1.5 m (error of 0.196 s). The assessment on the small opening remains unchanged.

## Refinement and conservation

Among the 24 comparisons, the maximum error between successive calculations decreases from 0.085 s (220 then 440 cells) to 0.046 s (440 then 880 cells). The 24 decisions are stable on the last two grids. The final error respects the 0.05 s benchmark. These comparisons between grids do not bound the error with respect to the continuous solution. The sonic duration calculated may remain more sensitive to the grid than the controlled delays. At N = 0.40, Y = 5.5 m, it decreases from 3.22 s to 3.13 s between the last two grids.

For N = 0.07 and Y = 5.5 m on the fine grid, the calculation leaves 2.026 kg in the pipes and rejects 0.340 kg at shutdown. The corresponding energies are 395.0 and 94.0 kJ. The maximum CFL of the 36 calculations is below 0.356. The relative balance errors at shutdown remain below 4.4 × 10⁻¹⁵ for the network and 1.6 × 10⁻¹⁴ for each branch, both in mass and energy. These are numerical checks. The experiment does not control these masses and energies.

## Scope

The benchmark adds measured delays after a significant expansion at several branches of the same network. It lacks the measured opening law, synchronized raw data series, gas and wall temperatures, and a balance of rejected flow. The contraction coefficient and friction come from [a numerical study of 1993](https://www.jstage.jst.go.jp/article/isfp1989/1993/2/1993_2_595/_pdf/-char/en#page=3) which already included these experiments. The advance on the small orifice cannot be attributed to a single cause. A next comparison should isolate the effects of the wall and outlet flow on the right reference before examining their transfer to the network.

Even in full cross-section, a discharge through an end equipped with an opening device does not reproduce a two-lip rupture. Air at 591 kPa does not characterize natural gas at high pressure. **The [rejection R21](../README.md) remains necessary.** No network engine calculation is involved here.

## Replay

From this directory, the rapid check uses the standard Python library and verifies readings, balances, three meshes, decisions, and rejection cases based on the preserved trace.

```sh
python3 -B -m unittest -v test_branches.py
python3 -B comparer.py
```

The scientific replay requires also a C++17 compiler (here G++ 13.3). The program has no access to experimental values. It prints one line per configuration and per mesh, with times in seconds. The tests compare all quantities at replay with a relative tolerance of 10⁻⁸ or an absolute tolerance of 10⁻¹⁰ for very small values.

```sh
set -eu
d=$(mktemp -d)
g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O3 -ffp-contract=off banc.cpp -o "$d/banc"
"$d/banc" > "$d/trace.csv"
REJEU_E06="$d/trace.csv" python3 -B -m unittest -v test_branches.py
python3 -B comparer.py "$d/trace.csv"
```
