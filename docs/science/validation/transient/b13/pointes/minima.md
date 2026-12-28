# Is an hourly output sufficient to control the minimum inventory?

On the 10% ramp, the minimum inventory read at round hours exceeds by **1,119 kg** the same trajectory's minimum at 75 s. The adaptive step reduces this information gap, but before any output reduction, its minimum remains **182 kg** above that at 75 s. A second calculation with an additional date reduces this gap to **1.19 kg**. These comparisons pertain to simulations of the same model. No value is a physical measurement of the inventory.

[Protocol of 28 calculations](campagne/README.md) · [Data of minima](extrema_pointes.json) · [Targeted recalculations](cibles.json) · [Balance of accepted steps](../../../../model/07-numerics.md#pressure-and-linepack-at-end-of-time-step)

## Separate the sources of discrepancy

The four GasLib-135 ramps are restarted, with the 29 bypass stations forced. All meshes include the 24 round hours from 1 h to 24 h. The initial recording is missing in the benchmark samples. We therefore limit **all** minima to the same closed interval from 3 600 to 86 400 s. No interpolation occurs in the inventory or pressure comparison values.

1. **Reduction of outputs.** On the same calculation at 75 s, subtract the minimum of all end-of-step values from the minimum of the 24 hourly outputs. The difference is non-negative. For pressure, perform this separately at each node and retain the largest difference. This difference does not measure a bound violation.
2. **Mesh change.** Compare the minima of complete series, each mesh keeping its own dates. The differences include integration and sampling errors. The mesh at 150 s controls the reference sensitivity to 75 s. The adaptive method uses the first measured passage at 1 800/15 s.

| Rise | Pressure masked by hourly outputs (Pa) | Inventory masked (kg) | Minimum at 150 s minus minimum at 75 s (kg) | Adaptive minimum minus minimum at 75 s (kg) |
|---|---:|---:|---:|---:|
| 0.01 % | 0.133 | 1.431 | +0.001 | +0.203 |
| 1 % | 12.980 | 139.641 | +0.304 | +21.522 |
| 5 % | 70.161 | 631.772 | −0.037 | +104.940 |
| 10 % | 176.777 | 1 119.186 | +1.428 | +182.472 |

At 10 %, the most sensitive node to reduction is `sink_99`, with a dip at 69 975 s against 68 400 s at round hours. The linepack reaches its minimum at 78 075 s on the reference at 75 s and at 78 512.22 s on the adaptive calculation. The threshold B13 of 10 kg applies to differences **at common dates**. A good agreement at noon and at other hours does not therefore guarantee the accuracy of the dip.

## Recalculate near the dip

Exploratory test designed after reading the first campaign. The algorithm selects the date from the sole adaptive trajectory. It identifies the lowest inventory, verifies that it is strictly bounded by two higher inventories, then fits a second-degree polynomial to the three time-inventory pairs, respecting unequal steps. It rounds the abscissa of the peak to the second and rejects any instant less than 15 seconds before an existing step end.

The second run starts from the beginning and appends a timestamp to the linear ramp with the exact value of the imposed profile at that instant. It retains the 24 hourly timestamps. **Only the recalculated inventory is retained.** The addition may modify subsequent steps. Across the four cases, the added timestamp becomes the observed minimum.

| Rise | Added timestamp (s) | Accepted steps | Recalculated minimum minus minimum at 75 s (kg) | Largest hourly deviation (kg) | Additional simulation duration (s) |
|---|---:|---:|---:|---:|---:|
| 0.01 % | 77 898 | 49 | −0.004 | 0.010 | 1.824 |
| 1 % | 77 915 | 62 | −0.613 | 0.770 | 4.484 |
| 5 % | 77 977 | 77 | −1.004 | 2.565 | 5.321 |
| 10 % | 78 050 | 88 | +1.188 | 8.442 | 7.104 |

The additional durations are single passes on a shared node. At 10%, the first measured pass and the second simulation together total **15.86 s**, excluding loading and export. The final four balances remain below 0.025 g in absolute value. At common timestamps, the maximum deviations against the 75 s step are below 1.32 Pa, 0.000086 kg/s, and 8.45 kg. The kilogram-level deviations at the trough are comparable to the reference sensitivity. They do not constitute an error bound.

The approach assumes a regular neighborhood. Avoid this adjustment near a jump, a switch, a plateau, or a competing trough. Another minimum may be absent from all observations. The default tuning remains unchanged. For a sensitive decision, refine the grid and also compare the times and values of the extrema.

## Reproduce

Replay the [initial campaign](campagne/reproduction.md). From this directory, define `first` as its results directory. Prepare another directory `second` following the same instructions until the creation of `d14-proof.rs` and the copying of the scripts. Before launching the container for this second run, execute the following commands with absolute paths.

```sh
python3 -B extrema_pointes.py "$first/runs" > "$first/minima.json"
python3 -B cibler.py "$first/runs" > "$second/cibles.json"
patch --fuzz=0 -p1 -d "$second" < cibler.patch
```

Re-run the compilation and calculation steps with `out="$second"`. The variant performs only four calculations. Then re-read the two sets.

```sh
python3 -B controle_cible.py "$first/runs" "$second/runs" > "$second/comparaison.json"
```

[Read minima](extrema_pointes.py) · [Select timestamp](cibler.py) · [Modify benchmark](cibler.patch) · [Compare results](controle_cible.py)

## Identify a timestamp to examine in its own file

For a local [calculation](../../../../../quickstart.md#run-calculations-from-the-command-line) on a regular profile, retain all time-step ends. Launch from this directory `python3 -B cibler.py resultat.json`. The script rejects a terminated calculation, an incomplete inventory, and an unbounded minimum. It provides only a date in seconds from the start. Verify the regularity of solicitations and solver constraints before adding it to `request.output_times_s` in a copy of the calculation file. Preserve earlier dates, sort the list, restart the solver, and compare the two results. The 15 s guard used here corresponds to this experiment. It does not guarantee feasibility for another minimum time step. [Selector tests](test_cibler.py)
