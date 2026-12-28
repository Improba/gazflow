# R12 · Masked flow on a new time-stamped trajectory

**The synthetic reference exceeds the 0.5 kg/s threshold.** The maximum error is **0.1294 kg/s** over 144 intervals. With two delayed measurements and one missing measurement, the estimator maintains this accuracy over the 140 intervals where flow is identifiable. It signals the four expected rejections, including one at peak, and restarts without modifying previously published results. [Protocol before draw](protocole.en.md) · [Sealed results](resultats.json)

| Replay of the same trajectory | Published flows | MAE (kg/s) | Maximum (kg/s) | Coverage on published flows | Published peaks |
| --- | ---: | ---: | ---: | ---: | ---: |
| Receipt within deadlines | 144/144 | 0.04328 | 0.12939 | 144/144 | 15/15 |
| Delays and gaps | 140/144 | 0.04340 | 0.12939 | 140/140 | 14/15 |

The calculation uses both pressures and temperatures and the flow rate at the inlet. The estimated quantity is the average flow rate over the last minute. The inventory variation represents up to 4.836 kg/s along the trajectory. The estimation without inventory variation yields a MAE of 1.585 kg/s in nominal terms. On 143 common dates, the MAE is 0.04321 kg- s for the estimation and 0.25267 kg/s for maintaining the estimated flow rate from the previous cycle. The maximum half-width of the intervals is 0.266 kg/s. The threshold and the processing order of the clocks have been set prior to the calculation.

The [H₂-SimNet transfer](../README.md) remains unresolved, with a maximum error of **1.173 kg/s**. This series does not provide active temperature measurements nor a direct inventory measurement required for the new calculation. The perturbed member `down/constant_segment/startdelayC1` in the H₂-SimNet V2 archives lacks a time column in both clean and noisy versions. The check only read their headers. A line number provides neither the measurement time nor the reception time. The documentation also does not link this member to a scenario execution log. [Public data](https://zenodo.org/records/17871393) · [Provenance audit](../../h2-simnet-d02/physique/provenance/README.md)

## Reproduction

Since this folder, using Python 3.11+ and its standard library, a passage directory still does not exist. The prediction reader receives the authorized stream on its standard input. The two files `*.predictions.jsonl` are sealed prior to notation.

```sh
sha256sum -c avant-tirage.sha256
python3 -B -m unittest -v
r12_workspace=$(mktemp -d)
r12_passage="$r12_workspace/passage"
r12_seed=9925754796733021179
python3 -B trajectoire.py prepare "$r12_passage" --seed "$r12_seed"
python3 -B -I estimer.py < "$r12_passage/nominal.jsonl" > "$r12_passage/nominal.predictions.jsonl"
python3 -B -I estimer.py < "$r12_passage/retards.jsonl" > "$r12_passage/retards.predictions.jsonl"
r12_seal=$(python3 -B trajectoire.py commit "$r12_passage")
cmp scelle.json "$r12_passage/scelle.json"
python3 -B trajectoire.py score "$r12_passage" --seed "$r12_seed" --seal "$r12_seal" > "$r12_workspace/resultats.json"
cmp resultats.json "$r12_workspace/resultats.json"
```
