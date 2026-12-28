# R14 · Counting discrepancies to verify

Out of the 35 rejections in the benchmark, the historical alarm detects 58 of the 70 losses. The remaining 12 episodes are still missed by the alarm. Each of these cases shows a counting discrepancy on the annotated pipe segment, occurring after 127 s from the physical start and 67 s from the first closure of the loss. The two time intervals required for confirmation lead to a signal at the second closure, received 7 s after that event. The 12 discrepancies occur before the end of the three-minute episodes.

[Signal calculation](methode.md) · [Protocol before scoring](protocole.md) · [Detailed results](resultats.json)

## Measurements on the 35 rejections

| Index deficiency | Losses with alarm | Losses with discrepancy on the correct pipe segment, without alarm | Minutes-pipes showing a discrepancy during a loss event |
| --- | ---: | ---: | ---: |
| Late intermediate index (`late`, 2 targeted trials) | 0/4 | 4/4 | 8 |
| Intermediate index reset to zero (`reset`, 2 targeted tests) | 0/4 | 4/4 | 6 |
| Absence of the three indices (`outage`, 2 targeted trials) | 0/4 | 4/4 | 8 |
| Other cases (29 trials) | 58/58 | 0/58 | 0 |
| Total | 58/70 | 12/70 | 22 |

The secondary signal appears on 11 upstream and 11 downstream minutes-pipes. The 22 discrepancies occur on the annotated pipe segment of a loss. Over the 455 minutes outside loss and outside initialization, there are zero discrepancies for 910 minutes-pipes and 24 false historical alarm events. Zero is not a null rate. By the rule of three, the upper bound at 95% for the loss-free discrepancy rate is 3/910, or 0.33% per minute-pipe, and 3/455, or 0.66% per minute-pipe. These bounds assume independent minutes. Persistence over two closures makes them dependent, and thus the real bound is higher. In the six targeted trials, the secondary signal is absent over the 78 minutes of rejection outside loss, corresponding to 156 minutes-pipes. The [balance unavailability events](../surveillance46/README.md), which have their own role, cover the 12 missed losses and 6 of these 78 minutes.

The first alarm occurs at 127 s for 55 losses and at 187 s for the other 3 cases, after the end of the episodes for these three queue cases. All first alarms correctly identify the annotated pipe segment. The 70 cycles received more than 60 s after their closure remain within the 700 received cycles. The discrepancy to verify and the alarm each have their own reception delay. The [R14 reference case objective of 120 s](../r14-horloge.md) applies to alarms. These discrepancies do not constitute any additional detection.

## Three complementary tests

The shared bias of the outlet of `0-shared-registers` is combined with a cut of the intermediate index, at minutes 15 to 17. The outlet flow rate, its references, and its index collectively underestimate the delivery. The engine emits two downstream deviations of 0.90 ± 0.067 kg/s at closures 16 and 17, during a period without loss and without alarm. The deficit is consistent with available measurements despite the common error.

With the same index defect and a bias of 0.90 kg/s limited to the intermediate flow, the apparent upstream deficit is accompanied by an opposite downstream gain. The global balance remains balanced and no deviation is issued. With the shared bias limited to closure 15, no deviation is issued in the sequence of the three closures. The persistence avoids relaying this isolated defect.

The three complementary tests remain distinct from the 35 rejections. The campaign reuses the trajectories and places targeted unavailability events at selected instants. The observed frequencies do not extrapolate to field conditions.

## Reproduction

From the root of the storage, after the [Docker preparation](../../quickstart.md), select a new output folder.

```bash
sortie=$(mktemp -d)
docker compose run --rm --no-deps -T -v "$sortie:/out" back sh -ec '
  sh ../docs/testing/surveillance45/rejouer.sh /out/reference
  python3 -B ../scripts/surveillance47/evaluer.py \
    /out/reference/essais /out/rejeu47 target/debug/gazflow-back > /out/resultats.json
  diff -u ../docs/testing/surveillance47/resultats.json /out/resultats.json
'
```

The [reader](../../../scripts/surveillance47/evaluer.py) checks values from timestamped inputs, then applies annotations to receipts. It compares verdicts, evaluations, index checks, receipts, and proposed flow rates across the 700 closures. Commands also verify the results of the surveillance [42](../surveillance42/README.md), [45](../surveillance45/README.md), and [46](../surveillance46/README.md). Fingerprints are compared at each opening of the same journal. A suffix just calculated contains the new machine durations for forecast D04.

Compatibility checks on archive copies have reproduced the 42 complete GFS1 journals identically. For seven GFS1 prefixes stopped at 24 actions, the already committed receipts and fingerprints are identical. The receipts from the recalculated suffix retain their decisions and measurements. A new opening also reproduces the fingerprints of the sealed suffix.
