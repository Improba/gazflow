# D02 · Pressure and flow rates masked on MetroPT2

**The pressure benchmark shows an offline estimation failure at the specified thresholds. The reported flow remains constant in all eight selected excerpts.** The experiment masks two sensors at the same time on an instrumented compressed-air module in the Porto metro. It provides a pressure measurement for this module that is independent of H₂-SimNet. This benchmark is insufficient to qualify variable-flow estimation or estimates of the state of a gas transmission network. [Primary MetroPT2 v2 repository](https://doi.org/10.5281/zenodo.7766691) · [Instrumentation description, §2](https://link.springer.com/article/10.1007/s41060-026-01039-3)

## Result reserved

The [protocol](protocole.en.md) masks `TP3`, the panel pressure, and the flowmeter `Flowmeter`. The compressor pressure, oil temperature, and motor current at the same instant are the only inputs. The model was calibrated on 9,426 lines. Intervals were calibrated on 6,253 additional lines. The test comprises three blocks: 21 May, 13 June, and 5 July 2022, totaling 9,305 dates and 9,302 common comparisons across persistence. No interval exceeding 2 s was observed within the eight blocks. Dates were preserved with the original precision and temporal reference of the file.

| Target | Estimator MAE | Persistence MAE | Fixed reference MAE | Interval, half-width | Coverage |
| --- | ---: | ---: | ---: | ---: | ---: |
| `TP3` | 0.29736 bar | 0.29690 bar | 0.50196 bar | 0.55591 bar | 8 166/9 305 (87.76 %) |
| `Flowmeter` | 0 m³/h | 0 m³/h | 0 m³/h | 0 m³/h | 9 305/9 305 (100 %) |

The fixed reference is the median of the target during calibration. Persistence reuses the previous estimation if it is no older than 2 s. The MAEs in the table share the same dates. Pressure improves the fixed reference but fails to outperform persistence across all three blocks. It fails to meet the 90% coverage threshold over the entire period. The bias is −0.108 bar and the 95th percentile of absolute error is 0.762 bar. Coverage drops to 76.5% in the first test block, compared to 94.2% and 92.9% in the subsequent two blocks. The panel pressure varies from 8.006 to 10.146 bar during testing. The measured flow rate remains constant at **0.25 m³/h** over the 24,984 dates read, including adjustment, calibration, and test phases. The physical origin of this plateau remains undetermined. A 100% coverage and zero error describe this constant value. The strict MAE criterion fails for flow. [Results and fingerprints of the three blocks](resultats.json)

A validation under variable operation requires time series in which the measured flow rate varies over sufficiently separated blocks. The blocks of this experiment were fixed without filtering either flow rate values or incident ratios. The intervals are empirical. Their coverage depends on operating regimes and autocorrelation. The metadata consulted specify units of bar and m³/h. They leave open the absolute or relative reference of pressures and the conditions of the published volume. [Authors' articles, sensor descriptions](https://link.springer.com/article/10.1007/s41060-026-01039-3)

## Origin and replay

Bruno Veloso, João Gama, Rita Ribeiro, and Pedro Pereira, *MetroPT2: A Benchmark dataset for predictive maintenance*, v2, July 18, 2022, CC BY 4.0. Eight 512 KiB segments were downloaded on December 20, 2026, totaling 4 MiB. Each request verifies HTTP status 206, bounds, size, and declared total length. Fingerprints cover the actually received segments. The MD5 of the complete file is provided by Zenodo. [Primary file MetroPT2.csv](https://zenodo.org/records/7766691/files/MetroPT2.csv?download=1) · [Metadata and checksums published](https://zenodo.org/api/records/7766691) · [CC BY 4.0 License](https://creativecommons.org/licenses/by/4.0/)

The model and its thresholds were sealed on December 20, 2026, at 10:32:02 UTC, prior to acquisition of the reserved segments, which ended at 10:32:12 UTC. The predictor read only the masked inputs from a dedicated directory. Its results were sealed at 10:32:23 UTC prior to evaluation. Local fingerprints make these steps verifiable. Four tests verify masking, temporal constraints, rejections, and elementary computations. A replay in a new directory reproduced the model, manifest, masked observations, targets, predictions, and verdict bit by bit. A faulty prediction fingerprint was rejected before reading the targets. The computation uses a standard Python interpreter. The raw exports are local inputs from the replay. [Sealed before access](avant-ouverture.sha256) · [Sealed before evaluation](avant-notation.sha256)

In a new replay directory, with `estimation.py`, `protocole.md`, `fetch.sh`, and `test_estimation.py`. Reuse previously downloaded files `plage-*.csv` if available.

```sh
python3 -B -m unittest -v
# Pour acquérir les entrées si elles manquent.
bash fetch.sh ajuster
nice -n 18 python3 -B estimation.py ajuster
modele=$(sha256sum modele.json | cut -d ' ' -f 1)
sha256sum protocole.md estimation.py modele.json fetch.sh
# Pour acquérir les entrées réservées si elles manquent.
bash fetch.sh tester
nice -n 18 python3 -B estimation.py preparer --modele-sha256 "$modele"
mkdir prediction
cp modele.json manifeste-test.json observations.json prediction/
(cd prediction && nice -n 18 python3 -B ../estimation.py predire --modele-sha256 "$modele")
cp prediction/predictions.json predictions.json
predictions=$(sha256sum predictions.json | cut -d ' ' -f 1)
nice -n 18 python3 -B estimation.py noter --modele-sha256 "$modele" --predictions-sha256 "$predictions"
```

The evaluation returns code `1` and writes `resultats.json` for this negative result. Code `2` indicates an incompatible or incomplete directory. To recover the flow rate profile, the reader allows re-reading the eight segments without affecting the estimation.

```sh
python3 -B - <<'PY'
from estimation import FIT, CAL, TEST, read_blocks
for group in [FIT, CAL, TEST]:
    groups, _, _ = read_blocks(group)
    flow = [target[1] for rows in groups.values() for _, _, target in rows]
    print(len(flow), min(flow), max(flow))
PY
```
