# Protocol R14 · Availability of balances

Criteria established prior to computing new scores on the receipts from the [independent-index campaign](../surveillance45/protocole.md). The observation unit is a minute closure, within a single replay.

## Diagnosis

1. Read the `gazflow-shift-result/v1` receipts in collector order. The segment set is `up` and `down`. At each closure, require that `assessment.unobservable_sections` exactly completes the keys of `assessment.balances`. Base the windows on this single field. The availability diagnostic ignores verdicts, alarms, pressure conclusions, and loss labels.
2. Isolate the first closure, whose balances request a prior state. Group the subsequent closures by segment and consecutive minute series. The UTC windows include the first closure and exclude the next boundary after the last closure. Retain the first receipt within each window.
3. Count separately the receipts strictly more than 60 seconds after closure and cycles performed without any receipt. These latter form a suffix and their availability remains unknown. Their UTC position remains unknown if neither a receipt nor the first closure declares the origin of the series. A late receipt retains its availability status at closure.
4. Index controls are treated as receipt context. A contradiction or absence of data may render a balance unavailable. An unavailability establishes a balance deficiency without any physical cause or loss location attribution.

## Retrospective notation

Require all 35 complete campaign results, each with twenty received cycles. The 32 paired runs cover combinations of the two trajectories, eight faults (`entry`, `middle`, `exit`, `multiple`, `shared`, `late`, `reset`, `outage`) and two versions (`meters`, `registers`). For trajectory index `i` equal to 0 or 1, the annotated loss windows cover cycle closes `3+i` to `5+i` upstream and `9+i` to `11+i` downstream, inclusive. The three runs `common`, `late` and `missing` have two downstream outages, at cycle closes 1 to 3 and 6 to 8. These windows come from the campaign scenarios
45. The first closure has index zero.

The targeted group is fixed to the six tests `late`, `reset` and `outage` with indices and the two trajectories. A loss is missed if no received signal issued within its annotated closures carries an alarm `simulated_loss`, either localized or ambiguous. The availability measure is computed before opening these alarms to establish the denominator of missed losses.

A missed loss is covered if at least one of its closures carries the unavailability of the annotated section. Count, per episode, the closures covered and indicate the first reception of a signal intersecting the episode, even when the unavailability window starts earlier. Measure the delay from the physical start (60 s before the first annotated closure) to the first annotated closure, and also from this first closure. Compare the received time to the physical end of the episode, equal to the last annotated closure.

Outside all annotated losses, count, excluding initialization, the minutes during which at least one pipe is not observable. A pipe minute is counted once per pipe, and a replay minute is counted only once even if both pipes are unavailable. Report these two denominators, as well as the default and per-pipe targeted groups. Minutes outside loss signals remain data unavailability events. The protocol sets no success threshold, corrects no loss verdict, and qualifies no instrumental independence in operation.
