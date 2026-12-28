# R21 · Is the local flow rate sufficient to explain the discharge delays?

**The 24 calculated passages arrive too late** with this heat transfer law and a wall maintained at 288 K. For the orifice of 7.4 mm and twenty branches of 5.5 m, the pressure drops by 17% at take-off 6 after **11.08 s**, compared to approximately **9.32 s** on the experimental curve. The straight tube already exhibits a delay of 1.35 s. In the eight configurations with branches, the trunk contributes more than 98.5% of the net heat received by the gas on the fine mesh.

[Protocol before calculation](protocole.md) · [Measurements and geometry](../branches50/methode.md) · [Local law](convection.inc) · [36 simulations](debit.csv) · [Checks](test_debit.py)

## Comparison of delay times

We reuse the air discharge benchmark at 591 kPa from Hasegawa, Kawaguchi and Tanaka (1988). The calculation retains the contraction of 0.80 and Darcy friction of 0.03. Only the heat transfer coefficient of the [wall at imposed temperature](../branches50/thermique.md) is varied. No experimental delay is involved in its determination.

At take-off 6, at 432.1 m from the outlet and at the end of the branch of length Y, each pair provides **reading / calculation** in seconds. N is the nominal area ratio between the orifice and the tube. The last column compares the effect of long branches against the reference case with identical orifice. Differences are computed before rounding on the 880-cell mesh.

| N | Reference case | Y = 1.5 m | Y = 5.5 m | Difference between long branches and reference case |
|---:|---:|---:|---:|---:|
| 0.07 | 7.51 / 8.86 | 7.55 / 9.47 | 9.32 / 11.08 | 1.80 / 2.22 |
| 0.24 | 4.34 / 5.63 | 4.64 / 6.01 | 5.71 / 7.02 | 1.37 / 1.39 |
| 0.40 | 4.05 / 5.29 | 4.19 / 5.64 | 5.08 / 6.59 | 1.03 / 1.30 |
| 1.00 | 3.87 / 5.10 | 4.00 / 5.45 | 4.84 / 6.35 | 0.97 / 1.25 |

None of the 12 dates at point 6 nor the 12 dates at the 3 taps to 5 fall within the graphical margin of ±0.20 s. The delays range from 0.442 to 1.918 s. Compared to the [adiabatic calculation](../branches50/README.md) which achieved 13 agreement on 24, the absolute error reduces only at the 3 tap for N = 0.07 on the benchmark and with long arms. It increases for the seven other dates of this opening and the fifteen dates of the other openings. Four of the differences are positive. The one at N = 0.07 exceeds the margin of ±0.40 s by 0.023 s, i.e. approximately two pixels. This discrepancy is more fragile than that of the dates themselves. The [detailed report](debit.py) provides each date, the mesh differences, and the decisions.

## Origin of the calculated heat

In each cell after deceleration, mass flow per unit area determines Re = |ρu| D / μ. The [protocol](protocole.md) fixes the properties and the Nusselt correlation from [equations 10, 12 and 13 of Munkejord et al.](https://www.pvv.org/~stm/dring/depress-mix-exp.pdf#page=14). For the ideal gas in the benchmark, Pr is 0.7311. The coefficient h ranges from 3.28 W/(m² K) at low flow to 182 W/(m² K) at Re = 100 000 when the wall heats the gas. During heat exchange alone, mass and momentum remain constant. With C = ρ cv, energy received per unit volume is C (288 − T) [1 − exp(−4 h Δt / (D C))]. This integration is exact for the local step with frozen properties.

For N = 0.07 and Y = 5.5 m at rest on the fine mesh, the gas has received 34.48 kJ and rejected 0.446 kg at the outlet. The heat input supports pressure and extends the draining until the threshold. Durations differ according to the variants. The table distinguishes the balance signed by the absolute values of heat contributions, obtained by summing
|ΔQ| over the cells and time steps of each part.

| Part | Net heat (J) | Max Re | Re < 2 300 | 2 300 to < 3 000 | 3 000 to < 10 000 | Re ≥ 10 000 |
|---|---:|---:|---:|---:|---:|---:|
| Trunk | 33 972 | 126 075 | 0.48 % | 0.30 % | 5.46 % | 93.76 % |
| Twenty branches | 504 | 34 415 | 98.92 % | 0.15 % | 0.64 % | 0.30 % |

The Dittus-Boelter formula is applied in the correlation reused starting at Re = 3 000. Its [usual range](https://www.et.byu.edu/~vps/ME340/TABLES/8.5.pdf#page=1) assumes Re > 10 000, a long smooth tube exceeding 60 diameters, moderate temperature differences, and established flow. The third class measures the extrapolated Reynolds number. The last class does not guarantee the other conditions. A 1.5 m branch measures only 54 diameters. Joints, tees, and flow reversals also disturb the development of profiles. The Nu = 3.66 plateau extends a laminar established model to rest and omits natural convection. Transport properties are fixed near the initial temperature and the wall does not cool. The [distinct measurements on pulsating air](../detente/experience42/README.md) illustrate the limits of an instantaneous estimation based on flow rate.

## Checks and scope

The 24 time steps are reached and delayed on the three meshes. The maximum difference between successive meshes decreases from 0.143 to 0.072 s. **Eight of the last differences exceed 0.05 s** before rounding. At N = 1, the three time steps at point 6 are affected. At N = 0.40, these correspond to the reading 4 on the reference case and the long arms, reading 5 on the long arms, and readings 6 on the two setups with long arms. On the reference case at reading 4, the difference is 0.050005 s. For N = 0.07 and Y = 5.5 m, the net heat in the arms increases from 422 to 452 and then to 504 J. The local distribution remains sensitive to meshing, despite the stability of the sign of the error on time delays.

The maximum CFL is below 0.380. The relative mass and energy residuals at termination remain below 1.5 × 10⁻¹⁴ for the network and 2.1 × 10⁻¹⁴ for each arm. The energy balance subtracts the signed heat from the final linepack plus the rejection. These checks do not validate the thermal law.

To distinguish the influence of the wall from that of the [contraction](../branches51/README.md), it would first be necessary to simultaneously track the gas and wall temperature in the trunk, the device travel, and the flow rate at the outlet on the right reference case. The computed distribution justifies this choice of measurement without establishing the cause of the actual delay. **The [rejection R21](../README.md) remains** for out-of-domain breaks. This autonomous bench does not modify the solver.

## Replay

Since this folder, using standard Python 3 and the adjacent folder `branches50`, verify the traces and display the 24 comparisons.

```sh
python3 -B -m unittest -v test_debit.py
python3 -B debit.py
```

The [preparer](preparer.py) checks the fingerprint of the [C++ bench](../branches50/banc.cpp) before inserting the local law and its diagnostics. At startup, six values of h are monitored from rest to turbulent regime, during heating and cooling. The replay with G++ compares the 30 fields of each line to the preserved trace, within 10⁻⁸ relative or 10⁻¹⁰ in field units.

```sh
set -eu
d=$(mktemp -d)
python3 -B preparer.py > "$d/banc.cpp"
g++ -std=c++17 -Wall -Wextra -Werror -pedantic -O3 -ffp-contract=off "$d/banc.cpp" -o "$d/banc"
"$d/banc" > "$d/debit.csv"
REJEU_DEBIT="$d/debit.csv" python3 -B -m unittest -v test_debit.py
python3 -B debit.py "$d/debit.csv"
```
