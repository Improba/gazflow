# How accurate is the 10% demand peak simulation?

On GasLib-135, three of the four step limits meet the temporal criteria
at common hourly times. The 3,600 s limit fails the inventory criterion.
The choice of mesh also shifts the inventory level even when each
simulation conserves mass well. The scenario uses 29 stations in forced
bypass. No field measurements serve as a reference here.

[Record and fingerprints](raffinement.json) · [Initial study](README.md) · [TR-BDF2 method](../../../../model/07-numerics.md) · [B13 thresholds](../README.md)

## Four step limits with step doubling

Withdrawals increase linearly by 10% until noon and then return to their
starting value at midnight. We retain the 3,533 cells, maximum cell length
of 2 km and tolerances from the [15 s diagnostic](README.md).
This requested minimum replaces the 60 s setting in the original benchmark,
where both estimators stopped at noon. The experiment leaves the software
defaults unchanged.

The pressure, flow and inventory columns give maximum absolute differences
from the fixed 37.5 s step at the 24 common hourly times without interpolation.
The last column changes only the reference step. Maxima cover 135 pressures,
170 signed flows and total inventory. Runtimes come from single runs on a
shared workstation across several test series.

| Step limit (s) | Accepted / rejected steps | Simulation (s) | Pressure (Pa) | Flow (kg/s) | Inventory (kg) | Inventory vs. 75 s (kg) |
|---:|---:|---:|---:|---:|---:|---:|
| 300 | 314 / 12 | 21.923 | 0.242352 | 0.000033476 | 0.228408 | 0.178 |
| 900 | 133 / 11 | 10.681 | 0.783338 | 0.000079711 | 1.774454 | 1.724 |
| 1800 | 90 / 18 | 6.847 | 1.329165 | 0.000086522 | 8.491797 | 8.442 |
| 3600 | 81 / 20 | 6.346 | 2.230891 | 0.000142903 | 11.612808 | 11.585 |

The criteria are 100 Pa, 0.01 kg/s and 10 kg, with an absolute balance
residual at 24 h limited to 1 g. All four balances meet this limit.
At 1,800 s, the largest inventory difference occurs at noon. At 3,600 s,
it occurs at midnight and exceeds 10 kg against both references. None
of the adaptive simulations in the table meets the 2 s budget. The four
trials establish neither an optimal limit nor a rule for other loads.

## When should temporal convergence be checked?

The fixed-step references finish without rejections and with an absolute
final balance residual below 1 g. For each pair, we measure the maximum
at the 24 hourly times, then at **576 times spaced 150 s apart**,
from 150 to 86,400 s. Both analyses use the same files. We added denser
sampling and the 18.75 s calculation after reviewing the first results.
The decision criteria for adaptive calculations still use hourly values.

| Sample times | Steps compared (s) | Pressure (Pa) | Flow (kg/s) | Inventory (kg) |
|---:|---:|---:|---:|---:|
| 24 | 150/75 | 0.310030 | 0.000058645 | 0.200605 |
| 24 | 75/37.5 | 0.077203 | 0.000013293 | 0.050150 |
| 24 | 37.5/18.75 | 0.019266 | 0.000032140 | 0.012526 |
| 24 | 150/37.5 | 0.387234 | 0.000058572 | 0.250755 |
| 576 | 150/75 | 0.533556 | 0.000762210 | 0.200605 |
| 576 | 75/37.5 | 0.229408 | 0.000452710 | 0.050150 |
| 576 | 37.5/18.75 | 0.181811 | 0.000259896 | 0.012526 |
| 576 | 150/37.5 | 0.642565 | 0.000845965 | 0.250755 |

![Maximum absolute flow differences on the hour and then every 150 s](../../../../../assets/raffinement-debit.svg)

For the 75 and 37.5 s steps, the maximum flow difference rises from
0.0133 to 0.4527 g/s under denser sampling. The latter occurs at 12:05
on `pipe_55`. Because the slope changes at noon, hourly readings alone
reveal little about this phase.

For each quantity, `D(h)` denotes the maximum difference between the
series at steps `h` and `h/2` at matching times. The step column gives
the first pair. The next pair halves both steps. The observed order
is `log₂[D(h) / D(h/2)]`.

| Sample times | First pair (s) | Pressure | Flow | Inventory |
|---:|---:|---:|---:|---:|
| 24 | 150/75 | 2.01 | 2.14 | 2.00 |
| 24 | 75/37.5 | 2.00 | −1.27 | 2.00 |
| 576 | 150/75 | 1.22 | 0.75 | 2.00 |
| 576 | 75/37.5 | 0.34 | 0.80 | 2.00 |

The inventory difference decreases by a factor close to four. At hourly
times, the maximum flow difference rises from 0.0133 to 0.0321 g/s on
the last refinement, explaining the negative order in the table. Across
the 576 times, it drops from 0.4527 to 0.2599 g/s. Pressure and flow
orders depend on the times selected. The location of the maximum may
also change between pairs. These ratios establish no uniform order
across the network. Reference differences at common hourly times remain
within one quarter of the B13 thresholds.

## How does maximum cell length affect results?

Maximum lengths of 2,000, 1,000 and 500 m give 3,533, 7,008 and 13,942
cells respectively. Each pipe is divided into an integer number of cells.
Actual length ratios therefore vary by pipe. Each mesh has its own
steady-state initialization.

The first three quantities are absolute maxima at common hourly times.
The last three are signed inventory differences, first mesh minus second.
The change column compares inventory changes from 1 h to 24 h.
These exports lack inventory at 0 h.

| Step (s) | Max. cell lengths (m) | Pressure (Pa) | Flow (kg/s) | Inventory (kg) | At 1 h (kg) | At 24 h (kg) | Change (kg) |
|---:|---|---:|---:|---:|---:|---:|---:|
| 75 | 2,000 / 1,000 | 0.383912 | 0.000032704 | 17.523704 | −16.423 | −17.380 | −0.957 |
| 75 | 1,000 / 500 | 0.094444 | 0.000008288 | 4.483615 | −4.205 | −4.448 | −0.243 |
| 75 | 2,000 / 500 | 0.478357 | 0.000040992 | 22.007319 | −20.628 | −21.828 | −1.200 |
| 37.5 | 2,000 / 1,000 | 0.383916 | 0.000032704 | 17.523709 | −16.423 | −17.380 | −0.957 |

At 75 s, the maximum inventory difference decreases by a factor of 3.91
between successive refinements. The offset between the coarsest and
finest meshes already reaches 20.63 kg at 1 h. The change over the next
23 h differs by 1.20 kg. No spatial acceptance threshold was set.

### How much of the offset predates the simulation?

An additional check repeats each steady-state initialization and computes
the [inventory of the initial profile](../../../../../../back/crates/gazflow-core/src/transient/study.rs) before any transient step.
Each cell's mass uses its volume and the mean of the densities at its
two ends. Values at 24 h come from the 75 s calculations. Signs follow
the convention of the preceding table.

| Max. cell lengths (m) | Difference at 0 h (kg) | Difference at 24 h (kg) | Difference in change over 24 h (kg) |
|---|---:|---:|---:|
| 2000/1000 | −16.407179 | −17.380477 | −0.973298 |
| 1000/500 | −4.200793 | −4.447610 | −0.246818 |
| 2000/500 | −20.607971 | −21.828087 | −1.220116 |

The level offset is already present at initialization. It combines the
effects of the discrete steady-state profile and inventory integration
over that profile. This check does not separate their contributions.
Comparing changes over the day reduces the effect of the starting level
while leaving a residual difference.

An additional temporal check at 1,000 m uses the same 24 hourly times.

| Steps (s) | Pressure (Pa) | Flow (kg/s) | Inventory (kg) |
|---|---:|---:|---:|
| 75/37.5 | 0.077190 | 0.000014817 | 0.050147 |

## Reproducing the check

1. Follow the [peak demand protocol](README.md#reproducing-the-tests) on `f20088e` or `ae9d35b`,
   whose `back` trees are identical. Keep two Rayon threads, the `1.10`
   factor, outputs at every step and hourly stops. The refinement
   measurements use this engine version from before the
   [Courant control change](../../../benchmarks/d14-full-networks/courant.md).
2. Retain the 150 and 75 s references from the first benchmark. With
   the launcher requesting a 15 s minimum, prescribe 37.5 and then 18.75 s
   and test adaptive step doubling with the four limits in the table.
   Environment variables use a decimal point.
3. Prepare two copies of the 15 s launcher. Apply the [mesh patch](maille.patch)
   to the first and the [initial state patch](initial.patch) to the second using
   the protocol's `patch --fuzz=0` command, then rebuild each benchmark.
   On the first copy, prescribe 75 s with `GAZFLOW_D14_CELL_LENGTH` set to
   `1000` and then `500`, followed by 37.5 s at `1000`. On the second copy,
   add `GAZFLOW_D14_INITIAL_ONLY=1` and run the three meshes `2000`,
   `1000` and `500`. The time returned by this variant covers only
   initialization and is excluded from simulation timings.
4. Run the [reader](raffinement.py) on each pair of exports, for example
   `python3 -B raffinement.py ref75.json ref37_5.json --interval 150 --steps 75 37.5`.
   Omit `--interval` for hourly times and `--steps` for adaptive runs.
   Compare counts, balances and fingerprints with the record.
   The [offline tests](test_raffinement.py) recompute differences from the two values at
   the archived maximum. Finding the maxima across the full network
   requires a complete replay.
