# Missing losses and ambiguous locations on the reserved benchmark R14

On 10 trajectories and 627 time steps, 5 losses out of 7 are detected, all at 60 s. One observable loss remains below the threshold and one loss is excluded from the balances due to the nominal cycle unavailability. The recalculation finds no discrepancy between the fixed rule and the archived decision across the 627 time steps. The loss alarm produces no false triggering in this corpus, comprising 516 time steps outside the loss period. The official report remains **5/7** with precision **5/5**. The six losses for which at least one accepted balance is available are presented descriptively, with five detections among them.

## The two missed losses

| Trajectory | Prescribed loss and inclusive window | Observability according to the protocol | Quantified finding |
|---|---|---|---|
| `eval-07`, stable | Downstream, 0.13 kg/s, from 1,560 to 2,280 s | 13 accepted balances out of 13 | The lower bound ranges from 0.0300 to 0.0879 kg/s. Even the upper bound maximum, 0.2213 kg/s, remains below 0.30 kg/s. No overstep is likely to initiate confirmation. |
| `eval-08`, transition | Upstream, 0.93 kg/s, from 1,200 to 1,620 s | 0 accepted balances out of 8. The nominal reference is absent on the eight time steps, all covered by the unavailability alarm | The retrospective algebraic calculation based only on present flow rates and inventories yields lower bounds of 0.8377 to 0.8824 kg/s. The rule requires the current and previous references and admits none of these balances. The reference returns to 1,920 s, the first accepted balance at 1,980 s, after the loss. |

The first case has a positive residual despite its error bounds. The decision threshold leaves it below the alarm level. The second case highlights the effect of the admission rule, distinct from the absence of physical flow rates or inventories on the benchmark. The retrospective algebraic calculation documents this distinction. The score remains that of the rule applied during the replay, and the loss is fully masked in the denominator.

## The two ambiguous localizations

| Trajectory | First alarm and candidates | Reason for the second candidate | First unique localization |
|---|---|---|---|
| `eval-06`, peak | 1 980 s. Downstream and upstream. The downstream section, annotated, has a lower bound of 0.4437 kg/s. | Upstream balance unavailable at emission. The upper bound of the middle section is 0.0408 kg/s. | Downstream at 2 700 s, i.e. 720 s after alarm. First upstream balance returned, with an upper bound of 0.0722 kg/s. |
| `eval-10`, stable | 1 500 s. Downstream and middle. The downstream section, annotated, has a lower bound of 0.5301 kg/s. | Middle balance unavailable at emission. The upper bound of the upstream section is 0.0437 kg/s. | Downstream at 1 800 s, i.e. 300 s after alarm. First middle balance returned, with an upper bound of 0.0569 kg/s. |

The two ambiguities arise from a missing balance among the competing sections. No observable competing section exceeds the threshold with its upper bound at these two first emissions. The alarm location is noted at the first emission, yielding **3 exact unique locations and 2 ambiguous sets containing the annotated section**. The subsequent lifting appears during the same episode and is added as a follow-up information. It is distinct from the initial score.

## Reproducible method

The [D05 verification](incidents-d05.md) applies the [reader](../../scripts/incidents-d05/audit_losses.py) to both rejections and to the recalculated score before temporary file deletion. For existing private archives, launch from the root of the repository.

```sh
python3 -B scripts/incidents-d05/audit_losses.py "$DOSSIER_PREUVES_D05"
python3 -B -m unittest discover -s scripts/incidents-d05
```

The directory contains both diagnostics and the score, along with observations, annotations, and thresholds sealed in `entrees`. The reference protocol and manifest are those of the repository. It compares the recalculated balance against published values across the entire mesh with a reading tolerance of 2 × 10⁻¹⁰ kg/s. The decision threshold remains strictly above 0.30 kg/s on the lower bound, over two consecutive 60 s steps on the same section. The location retains sections without balance and those with an upper bound strictly exceeding the threshold. The comparison of decisions and candidates is exact. The reader prints the accounts, potential discrepancies, and details of the seven losses. The JSON diagnostic timestamps are expressed in milliseconds.

The check evaluates a chain of three synthetic volumes, with bounded errors and injected losses. It establishes compliance of the decision with its rule on these inputs and the effect of prescribed gaps. It neither specifies a physical detection threshold, nor a localization probability, nor an expected false positive rate on a real network. Bypassing the admission rule, changing a threshold, or simultaneously altering loss handling policies would require independent protocols and tests. The seven reserved events remain in their initial partition.
