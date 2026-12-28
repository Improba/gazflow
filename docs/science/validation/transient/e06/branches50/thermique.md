# Does a wall at fixed temperature correct the advance at the small orifice?

**Both tested exchanges delay the passage excessively.** On the nine time steps of the small orifice, the pressure drop at 17% was systematically premature in the [adiabatic benchmark](README.md). All nine passages become delayed with each thermal hypothesis. None fall within the ±0.20 s reading range. For the three larger openings, each of the fifteen absolute errors increases.

[Complementary protocol prior to these two calculations](complement.md) · [Trace at 25 W/(m² K)](paroi-25.csv) · [Trace at 100 W/(m² K)](paroi-100.csv)

## Time in seconds on the fine mesh, small orifice

| Take | Y (m) | Reading | Adiabatic | h = 25 | h = 100 |
|---:|---:|---:|---:|---:|---:|
| 3 | 0 | 6.09 | 5.05 | 6.45 | 6.79 |
| 4 | 0 | 7.13 | 6.15 | 7.95 | 8.30 |
| 5 | 0 | 7.54 | 6.56 | 8.52 | 8.86 |
| 6 | 0 | 7.51 | 6.63 | 8.61 | 8.96 |
| 6 | 1.5 | 7.55 | 7.08 | 9.24 | 9.58 |
| 3 | 5.5 | 7.40 | 6.32 | 8.19 | 8.53 |
| 4 | 5.5 | 8.92 | 7.69 | 10.06 | 10.41 |
| 5 | 5.5 | 9.32 | 8.20 | 10.77 | 11.11 |
| 6 | 5.5 | 9.32 | 8.29 | 10.89 | 11.23 |

## Exchange and balance

After the braking of the [initial scheme](methode.md), the mass and momentum of each cell are kept fixed during the exchange. The gas temperature is T = p/(287 ρ) and its volumetric heat capacity is C = ρ × 287 / 0.4. An infinitely capacitive wall at 288 K heats or cools the gas by unit volume at a rate of 4h (288 − T)/D. The exact integration of this single local step adds to E the amount C (288 − T) [1 − exp(−4h Δt/(DC))]. The positive heat counted toward the gas sums these signed gains multiplied by the volumes. The balance calculation includes this contribution in each branch and throughout the network.

At the last take for Y = 5.5 m and N = 0.07, the stopping balances yield 31.23 then 35.99 kJ received from the wall. At given density, the heat input sustains the pressure. The mass rejected before stopping increases from 0.340 kg without exchange to 0.439 then 0.452 kg. These masses correspond to different durations. This model omits wall cooling and the variation of the coefficient with flow rate. The [experimental record](methode.md) does not allow selecting a thermal law nor isolating the effect of the discharge coefficient.

Over the 72 simulations, the relative balance errors at stopping remain below 2.1 × 10⁻¹⁴ for the network and 1.8 × 10⁻¹⁴ for each branch, in both mass and energy. The reading decisions remain identical on the last two meshes for both hypotheses.

## Which discrepancies decrease?

On the orifice of 7.4 mm, h = 25 reduces the absolute error on three dates of the reference case and two dates with branches. At the 5th node of the reference case, the reduction is below 0.01 s, indistinguishable on the graph. For h = 100, only the 3rd node of the reference case approaches the measurement. These counts compare the centers of the marks without rounding.

At point 6, the calculated delay excess between the branches of 5.5 m and the reference case reaches respectively 2.28 and 2.27 s for N = 0.07. Both results are above the range of 1.80 ± 0.40 s. The other three openings remain within their difference ranges, although the dates themselves degrade. The error on the small opening is already visible in the straight tube. A thermal correction chosen solely for this case might degrade the others.

Among the 24 readings, only one remains within the range with h = 25, the 3rd node of the reference case at N = 0.40. Its error of 0.197 s is less than one pixel from the upper bound. With h = 100, none remain within the range. The stability of the ranking is insufficient to demonstrate convergence. For Y = 5.5 m in full section, the last grid error at point 6 reaches 0.070 s and then 0.079 s. **The 0.05 s reference is exceeded** for each thermal hypothesis. The comparison remains exploratory.

## Supplementary replay

Since this folder, the Python control of the [first campaign](README.md#replay) includes both thermal traces. To redo the 72 additional calculations and verify each value with the same tolerances, use the following commands.

```sh
set -eu
d=$(mktemp -d)
g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O3 -ffp-contract=off banc.cpp -o "$d/banc"
for h in 25 100
do
  "$d/banc" "$h" > "$d/paroi-$h.csv"
  python3 -B comparer.py "$d/paroi-$h.csv" "$h"
done
REJEU_PAROI="$d" python3 -B -m unittest -v test_branches.py
```
