# R08 · Steady-state restart of eight sectors

This development study reuses [G and the twelve regulated departures](radial.md) on the GasLib-4197 network. The proposed pressures are hypotheses. The public designation does not provide setpoints. No computed value here modifies the C05 day inputs.

## Results

| Steady state | Unpressurized nodes | Unpressurized pipes |
|---|---:|---:|
| G | 669 | 1 967 |
| Regulator at 383,825 Pa (70) | 656 | 1 916 |
| Then at 5 MPa (56) | 656 | 1 897 |
| Then at 2.5 MPa (56) | 656 | 1 897 |
| Then at 1.6 MPa (56) | 646 | 1 897 |
| Eight additional sectors | 545 | 1 570 |

The first two zones contain loops. The initial guess reuses flow rates and multiplies node and pipe pressures by the ratio of the new setpoint to the previous outlet pressure. The stages are successive steady-state solver initializations.

The [reader](sectors.py) then separates components at stations and regulators without internal derivation. The six zones 107, 1221, 1174, 3019, 2848, 1304 and the two coupled zones 1 and 1060 are named by the first identifier in lexicographical order, for example `innode_107`. For each zone, the mean is taken between the highest nodal minimum and the lowest nodal ceiling or regulator outlet ceiling feeding the zone. The maximum inlet pressure observed in the previous state is reduced to this mean, rounded to the nearest Pa. The resulting ratio is used to initialize the entire zone and to compute inlet setpoints.

Three adaptations were retained after development tests.

* On sector 1304, the upstream minimum of node 62 raises the lower bound to 801 325 Pa. With the first setpoint of node 60 at 801 325 Pa, node 62 drops to 801 068 Pa and exceeds its limits. The revised setpoint of 1 001 325 Pa maintains its regulated mode.
* Regulator 10 receives the maximum of the nodal minima from zone 1060, i.e. 701 325 Pa. It remains closed. Regulator 63 regulates the other inlet.
* Node 58 receives the lower bound of zone 1, i.e. 4 101 325 Pa. Node 65 is at 4 301 325 Pa. Prior to this last adaptation, the quality iteration fails after 80 cycles with both variants of regulator 10.

The final result eliminates 101 nodal overflows and 327 pipe overflows compared to the 1.6 MPa stage. No other identifier appears in the list. The seven floating references are preserved. The checks cover nominations, balances, operating modes, and regulated inlet pressures. They do not constitute a verification of all technical network limits. The central setpoint of 1 156 325 Pa for node 56 remains rejected in the previous experiment. The network remains unpressurized.

## Reproduction

Use an accepted G journal by the [G reader](radial.py), the external GasLib corpus `DAT`, and a new repository `OUT`. The fingerprints of the three corpus files and G commands are verified. Journals and intermediate inputs remain outside the repository. From the root of the repository, on the host with project quotas, launch the steps in order.

```sh
set -eu
a=scripts/r08-4197/sectors.py
for stage in r70 r56-5 r56-25 r56-16 sectors
do
  python3 -B "$a" "$DAT" "$G_LOG" "$OUT" "$stage"
  dir="$OUT/$stage"
  rc=0
  docker compose run --rm --no-deps -T -v "$dir/sector.json:/evidence/sector.json:ro" back \
    cargo test --locked --release -p gazflow-io --test r08_4197_sectors sector_restart \
    -- --ignored --exact --nocapture > "$dir/sector.log" 2>&1 || rc=$?
  printf '%s\n' "$rc" > "$dir/status"
  test "$rc" = 0
done
python3 -B "$a" "$DAT" "$G_LOG" "$OUT"
```

The Cargo status alone indicates that the benchmark has produced its journal. The last command rejects a resolution failure, an incomplete field, a different initial fingerprint, a balance discrepancy, or an additional violation. It requires the elimination of violations in the eight sectors and retains violations in the rest of the network. Pressure is verified at nodes, at endpoints, and within each pipe's cells.

To verify rejections, then execute `python3 -B scripts/r08-4197/test_sectors.py "$DAT" "$G_LOG" "$OUT"`. The tests modify memory copies of initial guesses, pressure references, limits, a nomination, and an equipment operating mode.

The [closure of two valves](cut.md) then applies published decisions from the CDF file and leads to [cumulative restarts](chain.md).
