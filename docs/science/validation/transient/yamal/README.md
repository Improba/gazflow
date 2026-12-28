# Yamal, comparison with a second numerical method

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

The [protocol](protocole.md) compares a hydraulic replay on an ideal pipe to the outputs of a [solver on a shifted mesh](https://www.sciencedirect.com/science/article/pii/S0307904X1830369X). The only observation injected into GazFlow is the first state of the series. Pressures, flows, and distances of the other states come from GasTranSim.jl. The comparison covers two independent discretizations of a simplified model. Neither the topology nor the chronologies describe the actual operation of the gas pipeline.

## Result as of December 20, 2026

The four trajectories from [report](verdict.json) satisfy the protocol. Each line compares 7 198 pressures and equivalent flow rates, at 122 positions and 59 dates after restart at 1 440 s. No reduction of step size nor any rejection.

| Cells | Time step in s | Accepted steps | Maximum deviation in Pa | Maximum deviation in kg/s | Maximum mass defect in g |
|---:|---:|---:|---:|---:|---:|
| 121 | 20 | 4248 | 4398.791 | 0.848084 | 0.291093 |
| 121 | 10 | 8496 | 4399.253 | 0.848086 | 0.488928 |
| 121 | 5 | 16992 | 4399.369 | 0.848086 | 0.603252 |
| 242 | 5 | 16992 | 4410.947 | 0.848075 | 0.958957 |

The largest discrepancies between codes occur at 57,600 s in outlet pressure and at 120.992 km in flow rate. Changing the time step from 10 to 5 s modifies results by at most 0.213 Pa and 0.000066 kg/s. Doubling the number of mesh cells at 5 s modifies them by at most 15.763 Pa and 0.003846 kg/s. The mass balance of the last line is close to the 1 g threshold. This check neither validates the actual friction nor reconstructs from [incomplete sensors](../../series/yamal-d02/README.md).

A first import was rejected before calculation. The node and the pipe carried the same external identifier `1`. The pipe is named `p1` in the local network without altering physical data.

## Why freeze the sources

In the [first version consulted](https://github.com/kaarthiksundar/GasTranSim.jl/tree/4a21da84e7cb94e3e6ef2b12cbe1d05810d49525/examples/data/yamal-europe), the withdrawals are 401.52 then 602.28 kg/s and the friction factor is 0.01065. The flow rate published at the end of the pipeline at 1,440 s is 400 kg/s. Using recent parameters would result in a comparison between different problems.

The [commit introducing snapshots](https://github.com/kaarthiksundar/GasTranSim.jl/commit/3b638762e4b43992e4df5ce744aaa87f14221080) provides the [calculation conditions](https://github.com/kaarthiksundar/GasTranSim.jl/tree/3b638762e4b43992e4df5ce744aaa87f14221080/examples/data/yamal-europe), the [launcher](https://github.com/kaarthiksundar/GasTranSim.jl/blob/3b638762e4b43992e4df5ce744aaa87f14221080/examples/yamal-europe-runs.jl), and the [conversions](https://github.com/kaarthiksundar/GasTranSim.jl/blob/3b638762e4b43992e4df5ce744aaa87f14221080/src/io/data_utils.jl). The launcher requests snapshots for the ideal gas and does not request them for the second CNGA execution. The boundary conditions of the 60 files are consistent with the protocol tolerances. This provenance check does not replace a replay of the original Julia program.

## Reproduction

Use Python 3.10+ and keep external files outside the repository. The 66 [fingerprints](sources.sha256) are verified before reading. Only the option `--fetch` contacts the public repository. The Rust example receives only the first file and also verifies its fingerprint.

```sh
# Racine du dépôt. Remplacer /results par le répertoire monté dans le conteneur.
D=docs/science/validation/transient/yamal
python3 -B "$D/compare.py" /results/original --fetch
python3 -B -m unittest discover -s "$D"

# Depuis back dans le conteneur borné, avec /results monté en écriture.
cargo test --locked --release -p gazflow-core --example yamal_restart
cargo build --locked --release -p gazflow-core --example yamal_restart
RAYON_NUM_THREADS=1 target/release/examples/yamal_restart \
  /results/original/yamal-europe-snapshot-0.json > /results/runs.jsonl
python3 -B ../docs/science/validation/transient/yamal/compare.py \
  /results/original --runs /results/runs.jsonl > /results/verdict.json
```

Code 1 accompanied by a report signals a breach or interruption. A corrupted or incomplete file causes a reading error without a verdict. The computation times for a single pass are indicative and do not serve to rank solvers.
