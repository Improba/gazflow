# Read protocol R14 · Deviations to verify

Read criteria fixed prior to score calculation. The secondary signal is evaluated on the 35 inputs of [campaign 45](../surveillance45/protocole.md). The inputs, chronologies, and published annotations remain identical. These trajectories were used in the previous campaign, and the six targeted faults were placed near losses. The scores describe this benchmark balance simulation.

## Replay and invariants

1. Open a new journal per input into the true `gazflow-back replay-shift`. Replay 24 actions, ending by restarting the journal and opening the journal again. Require the same receipts at the prefix, a final replay identical, and all closures settled. Verify the reception timeline and the number of actions and cycles.
2. At each closure, compare the full evaluation, verdict, plan status, scheduled flows, receipt, and index controls with reference receipts. The content fingerprints may evolve with the signal. Reproduce the published results of campaigns 42, 45, and 46.
3. A check to be verified is an input to `receipt.meter_discrepancies` for `up` or `down`. At closure, the pipe segment must be in `assessment.unobservable_sections`, without a computed balance. Require a finite residual and half-width, a lower bound strictly above 0.30 kg/s, a relevant unavailability index, two consecutive counting intervals, and admissible inputs according to [method](methode.md). The benchmark also checks the values on the three flow rates and the two linepack differences based on archived inputs, using the actually available measurements at closures. A signal with no pipe segment or value, issued at a closure or on an isolated interval, invalidates the replay.

## Scores

Annotations remain in the results reader. Index zero designates the first closure and the initial guess. Among the 32 paired scenarios, the inclusive windows are closures `3+i` to `5+i` for `up` and `9+i` to `11+i` for `down`, with `i` being the trajectory index. The three historical scenarios with indices have losses `down` at closures 1 to 3 and 6 to 8.

- For existing alarms, apply a count of 45 per episode and record the resolved segment or ambiguity. Distribute episodes among alarm, secondary deviation on the annotated segment in absence of alarm, and absence of both. Also publish any overlaps and deviations on the other segment. For each type of signal, retain the first applicable reception within the episode closures, the delay since the physical start and since the first annotated closure, and indicate whether the reception precedes the physical end.
- Count alarms and deviations separately on minutes outside loss periods, with two units for deviations. A replay minute counts once for one or two segments signaled. A minute-segment counts separately on each segment. The initial guess is listed separately and excluded from the denominators outside loss periods. Publish the precision per minute-segment for deviations, closures signaled per episode, and first delays. If no deviation is issued, its precision is undefined.
- Detail the six trials `late`, `reset`, and `outage` with indices according to protocol 46, then present the results on the 35 rejections. A received closure retains its emission time. Delays are measured from effective reception, and a reception equal to the physical end remains at the limit of the delay.

## Additional cases

- **Common cause.** Start from `0-shared-registers`, where outlet paths share a bias between minutes 15 and 17. Remove the intermediate index around this defect. A downstream pressure drop error may still occur, as flow rates and outlet reference cases could share an error. Fully circulate the input through the CLI and verify the presence of the expected false signal.
- **Redistribution between sections.** Start from a case with valid indices outside the pressure loss, introduce the same intermediate index defect, and create a bias of 0.9 kg/s only on the intermediate flow rate for three minutes. Verify the absence of error despite a persistent apparent deficit on one section. The global balance remains unchanged.
- **Isolated error.** Start from the common cause case, reduce the shared bias to a single minute, and retain the same intermediate index defect. Verify the absence of error in the relevant closure sequence.

The supplementary cases are counted separately from the campaign and are not used for tuning. An error is an indicator to be checked, with no loss verdict or R14 alarm delay assigned.
