# GasLib-582, select at 6 h from an estimated state

**The selection of [morning55](../matin55/README.md) does not change when the 6 h state is estimated rather than known.** Recalculated on December 25, 2026 with default storage ([thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage)), "delay" remains selected for all tariffs, with zero regret in realizations. The customer's reading makes the state much more accurate, but does not alter the decision.

For reference, the published calculation on December 23, 2026, under isothermal storage, yielded the same choice; it still passes the new check.

## What the operator knows

The estimation starts from midnight, derived from [two pressure measurements](../replan49/README.md) at 22 h and 23 h. The engine then follows the commands and load consumption of `sink_122` until 6 h. The setpoint of regulator 18 is assumed to be 61 bar, while it decreases from 61.02 to 61 bar before 3 h.

| Excess of `sink_122` (kg/s) | 0 h | 3 h | 6 h |
|---|---:|---:|---:|
| True | 0.25 | 0.25 | −3.75 |
| Reading tainted by error | 0.20 | 0.20 | −3.90 |
| No reading, assumed zero | 0 | 0 | 0 |

## Result

In parentheses, the isothermal values published on December 23, 2026.

| | Exact state | With reading | Without reading |
|---|---:|---:|---:|
| Storage error of `S` at 6 h | 0 | +108.6 kg (+122 kg) | −4 320.7 kg (−4 465 kg) |
| Storage error brought back to `T_réf`, `S0`, at 6 h | 0 | +116.8 kg | −4 471.5 kg |
| Largest pressure deviation at 6 h | 0 | 312.5 Pa (317 Pa) | −9 058.2 Pa (−9 052 Pa) |
| Expected cost of "holding", without surcharge | 18.96 € (18.96 €) | 18.96 € (18.96 €) | 18.96 € (18.96 €) |
| Expected cost of "return", at 0.02 €/kg | 3.86 € (2.54 €) | 3.86 € (2.54 €) | 3.86 € (2.54 €) |
| Closure issue E and margin M, at most E/M | 0.40 € for 3.86 €, 0.104 | 0.40 € for 3.86 €, 0.104 | 0.40 € for 3.86 €, 0.104 |
| Choice at all tariffs | Delay | Delay | Delay |
| Realized regret | 0 | 0 | 0 |

The six forecasts respect the bounds, the service, and the balances (up to 1.4 µg). Their final `S0` is at most 0.057 kg below the nominal inventory, within a tolerance of 0.5226 kg. The [inventory closure](../matin55/README.md#inventory-closure), the objective `E`, and the margin `M` are those from morning55. The three sequences start from the same state. An error on this state affects the three costs almost equally and cancels out in their comparison. It would weigh more near a pressure limit or between two adjacent cost sequences. Here, the smallest pressure margin is 31 325 Pa. At 6 h, `S` and `S0` differ by the temperature deviation of the gas, which is not the same in the true and estimated states; the error on `S0` is that of the pressures only.

The [criterion](critere.txt) was written before the computations. The realizations from morning55 were already known, and the inventory closure was modified after an initial relaxation-based recalculation. The choice is computed automatically and no tuning has been applied.

## Reproduce

Apply [replan56.patch](replan56.patch) to the `replan55` benchmark of [morning55](../matin55/README.md#reproduce), then compile. `/w` is the calculation directory of morning55: `amont/estimate/h24.json` is the estimated midnight state (fingerprint `753c3e22…`, recorded in the controller with the isothermal campaign's fingerprint), `m` holds the exact 6 h state and the morning55 results. `/w/e` contains directories `compte` and `aveugle`, each with a subdirectory `prev` and a file `releves.json`: `[0.2, 0.2, -3.9]` and `[0, 0, 0]`.

```sh
b=target/release/examples/replan56
export GRID=100 DEMANDE=annoncee
for k in compte aveugle; do
  $b /steady suivi /w/amont/estimate/h24.json /w/e/$k/releves.json /w/e/$k/h30.json > /w/e/$k/suivi.jsonl
  for n in garder retour decaler; do $b /steady $n /w/e/$k/h30.json > /w/e/$k/prev/$n.jsonl; done
done
python3 -B controler.py /w/e /w/m/continu.jsonl /w/amont/estimate/h24.json /w/amont/day1/day1.jsonl /steady dat /w/m/realiser.json
```

The last argument, optional, designates the morning55 results read for regret. By default, the controller uses those published in the repository. For an isothermal forecast, provide the isothermal realizations from the same benchmark. The [morning55 control](../matin55/README.md) rejects mixing storage laws or associating different tariffs. The [results](resultats.json) contain the six forecasts; the isothermal computation results are [preserved](resultats-isotherme-2026-12-23.json).

## Limits

- The true and estimated states come from the same physical model. A roughness, temperature, or composition error is not represented.
- The measurement errors are two manually selected cases, without statistical law.
- The declared demand for the sequence is identical in both estimations.
- One nomination, one active station, three sequences. No real measurements.
- The planning sheets requiring still equal end-storage values in isothermal storage are listed in the [morning limits55](../matin55/README.md#limits).
