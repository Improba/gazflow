# GasLib-4197 with the published bounds

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

For the hot nominations 1590 and 2476, boundary settings are compared for each pair. The [steady-state results](resultats.json) cover 23 270 boundaries per state. The 38 excessive pressures and the reverse flow in controlValve_1 disappear in both cases.

Valves 403 and 404 are closed, as are regulators 1 and 89. Regulator 80 maintains **54.5 bar absolute upstream**. Regulators 61, 81, 86, and 91 maintain 14, 20, 30, and 11 bar absolute downstream, respectively. The [preparation](preparer.py) also adjusts the solver's initial value. No boundary changes occur. The [check](verifier.py) separately verifies service and boundaries. Command settings still differ from the initial CDF choice in 81 groups out of 413, down from 85 before adjustment. Valve 22 is absent from the network. Full compliance with CDF remains open.

## Why reject the days

The programs [1590](1590act.json) and [2476](2476act.json) add to the benchmark controls an opposite modulation to sources 7 and 1. The exploratory tests of 24 h yield the following flow counts for time steps, prior to inventory correction. The trajectory durations exclude consignee search. Both calculations shared two cores.

| Nomination | Step | Pressures outside limits | Flow rates reported at regulators 2 and 13, then at station 8 | Inventory variation | Duration |
|---|---:|---:|---|---:|---:|
| 1590 | 356 | 0 | 176, 169, 131 | +5 009 kg | 272 s |
| 2476 | 439 | 0 | 190, 236, 159 | +6 716 kg | 342 s |

Flow reversals require a reevaluation of the control. A closed mass balance does not guarantee return to the initial inventory nor adherence to circulation directions. The [closure of the three valves](../isolement55/README.md), with no initial flow, eliminates these reversals during the day. The execution times exceed five minutes for 2476. These tests do not establish any validity between step ends.

## Reproduce both comparisons

From the back folder of the validation container, mount the complete GasLib corpus in read-only mode under /archive and make the subfolder dat/Nominations-4197-v1-20220119 temporary, empty, and writable (tmpfs). Never use the original nomination directory as a working space. Prepare a writable /out directory.

```sh
cargo build --locked --release -p gazflow-io --example echelle40
d=/app/docs/science/validation/transient/c05/secteurs54
b="$PWD/target/release/examples/echelle40"
python3 -B "$d/preparer.py" /archive dat/Nominations-4197-v1-20220119 /out/cas "$b"
python3 -B "$d/verifier.py" /archive /out/cas > /out/resultats.json
for n in 1590 2476; do
  "$b" --nomination "nomination_hot_$n.scn" "/out/cas/z$n.json" "/out/cas/z$n-seed.json" "/out/jour$n.json" - jour-strict "$d/${n}act.json"
done
```

The steady-state replay starts from N12. Daily exploratory tests used a separately prepared initial guess. Thus, adaptive discretization may result in different step counts during replay.
