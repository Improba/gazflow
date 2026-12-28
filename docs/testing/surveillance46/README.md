# R14 · Periods without observable balance

[On persistent flow rate discrepancies](../surveillance47/README.md) · The signal is distinct from the balance availability and alarm states.

In the six tests where an index defect masks losses, the twelve missed episodes coincide with a balance unavailability in their trunk. The first applicable signal is received before the end of physical duration of each episode, after 67 s for six episodes and 127 s for the other six. The loss remains missed in all twelve cases. The signal indicates which balances are missing, and both trunk lines are reported together in these six tests.

## Results

| Data defects | Missed losses covered, upstream | Missed losses covered, downstream | Minutes without signaled loss |
| --- | ---: | ---: | ---: |
| Intermediate record received after measurement closure | 2/2 | 2/2 | 2/26 |
| Reset of the intermediate index | 2/2 | 2/2 | 0/26 |
| Absence of the three indices | 2/2 | 2/2 | 4/26 |
| Total | 6/6 | 6/6 | 6/78 |

Delays are counted from the physical start, either 7 s or 67 s after the first closure of the loss. For each fault and each pipe segment, the same trajectory yields the longest delay. The fault index renders the balance unobservable at the second closure of the loss. In the other trajectory, unavailability begins at the first closure. The first signals are all received 7 s after their respective closure.

Both pipe segments are unavailable during each of these six minutes without loss, amounting to twelve minute-pipe segments over 156 minutes without loss and without initialization. Among the six homologous rejections without index, all twelve losses trigger an alarm, and none of the 78 minutes without loss exhibits unavailability.

The entire set of 35 rejections contains 700 received cycles, of which 70 occur more than 60 s after their closure. All committed cycles are received. After the 35 initialization closures, 58 minutes of upstream balance and 82 minutes of downstream balance are unavailable. Over the 455 minutes without loss and without initialization, 62 instances report unavailability on at least one pipe segment. Physical trajectories are reused between scenarios, with faults placed at selected instants. The terrain may contain common faults consistent with both balances. These figures describe the benchmark.

[Protocol before score](protocole.md) · [Detailed results](resultats.json)

## Independent diagnosis

The only indicator of unavailability is `assessment.unobservable_sections`. The reader requires its exact complement in `assessment.balances` for `up` and `down`. With independent inventories from R14, a balance can be calculated even in the absence of nominal forecast. The initial guess is the first closure and appears separately. Each window covers `[premiere_cloture_utc, fin_exclue_utc[` on the following closures. The first effective reception and its delay remain visible.

A reception occurring after 60 s maintains its balance state at its own closure. Committed cycles without reception are counted separately. Their dates remain unknown when no reception provides origin, unless `--premiere-cloture-ms` is given with the replay origin. An accepted reception may still await its confirmation. Windows are calculated on committed cycles. For an incomplete replay snapshot, future cycles fall outside coverage.

The reader checks the capacity of three unacknowledged messages and the consistency of the declared index points in the received records. It verifies the format of the fingerprints. Journal authentication and balance reconstruction from measurements are handled by the Rust replay.

## Reproduction

The controls use Python 3.10 or later and files `.result.json` already produced by `replay-shift`. From the root of the repository, adapt `essais` to the receipts folder. The campaign is repeated from the [acceptance test for monitoring 45](../surveillance45/README.md).

```bash
essais=../proofs/recus45/essais
outil=docs/testing/surveillance46/auditer.py
python3 -B "$outil" rapport "$essais/0-late-registers.result.json"
python3 -B "$outil" campagne "$essais" | cmp - docs/testing/surveillance46/resultats.json
python3 -B -m unittest discover -s docs/testing/surveillance46 -v
```

`rapport` writes a JSON diagnostic per segment. `campagne` requires the 35 expected files and returns the overall counters, comparisons of the six targeted tests, and episode details. Errors are written to the error output and produce exit code 2.
