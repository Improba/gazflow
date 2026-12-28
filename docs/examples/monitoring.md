# Replaying alarms and missing measurements

[Documentation](../README.md) · [Choose a study](../parcours.md) · [Step-by-step guide](../quickstart.md)

Use the archived timestamps to distinguish when a change happened, when a measurement arrived and when a decision became possible. The replay cases below include missed alarms and inconclusive results.

## Did an alert arrive in time?

In **Transitoire**, use **Lire les résultats** to open the JSON report
from `gazflow-back replay-shift`. The table distinguishes the section to
inspect, the message delay and whether the plan was valid at receipt.
Reliable message delivery guarantees neither detection nor correct diagnosis.

With the [new meter readings](../testing/surveillance45/README.md), the table shows whether cumulative
readings corroborate flow rates or a check is impossible. A discrepancy
may originate in the measurement chain.

[See the three minutes of disagreement between flow and meter readings](../assets/index-compteurs.png)

**When is a balance missing?** In the same view, open **Voir les
interruptions par tronçon**. Across [six metering failures](../testing/surveillance46/README.md), the gaps
cover all twelve missed losses. They also cover six of the 78 minutes
with no loss. A gap calls for a measurement check. It does not locate a leak.

![Duration and timing of interruptions on each section](../assets/disponibilite-bilans.png)

**What should I check during an interruption?** Across [35 replays](../testing/surveillance47/README.md),
the alarm locates 58 of 70 simulated losses. The remaining 12 now trigger
a metering discrepancy for review, received after 127 s. The verdict
remains indeterminate on the section with no balance. A bias common to
all instruments also produced two false discrepancies in a supplementary test.

![Metering discrepancy and unavailable meter reading on a section with no alarm](../assets/ecart-comptage.png)

**If the log storage is lost**, the [backup](../testing/reprise49/README.md) contains the first 24
actions. Transferring the next 38 before the failure also lets the
[standby](../testing/reprise50/README.md) recover all **30 receipts** exactly, in order and without
duplicates. The benchmark uses a full simulated request and several
containers on one host. The fourth alert is still missing after recovery.
If [transfer stops partway through](../testing/reprise50/interruption.md), the standby rejects fragments
without an end marker. Three of the four simulated interruptions require
access to the primary to complete the transfer.

[Replay the seven original scenarios](../testing/surveillance42/README.md) · [Understand the mass balance](../science/model/12-offline-estimation.md#verify-a-delivery-with-a-buffer-volume)

**If the primary is lost permanently**, [incremental recovery](../testing/reprise54/README.md)
retrieves the 24 confirmed actions on a separate volume. The next two,
copied without confirmation, are replayed. At the end of the scenario,
all 30 receipts appear exactly once. The test uses a single host and a
series known in advance. It still needs to be repeated between two
independent sites receiving live data.

## Can pressure measurements replace two missing flow rates?

On a [simulated meshed network](../science/validation/estimation54/README.md), the new estimator recovers two
injections simultaneously at **8 of the 12 time points** previously
rejected. The mean error across the 16 recovered values is 0.020 kg/s.
The four remaining rejections flag a late, suspect, averaged or
contradictory pressure reading. This Rust library option requires a usable
pressure gauge at the reference node and at each affected node.

## What if measurements arrive late?

**The reference command remains unchanged.** Two tests on separate
periods in 2023 checked **204 288 individual forecasts** in total. Over the
first period, recalibration reduces the error in 13 of 14 cases with
interruptions. It meets all criteria in 11 of 28 cases, compared with
14 for the previous method.

<details>
<summary>Compare methods, periods and errors at peak demand</summary>

The [experimental command-line fallback](../testing/prevoir45.md) forecasts demand for the
coming hour. In January and February 2022 it meets the criteria in
12 of 28 cases, compared with 7 for the previous fallback. Among the
14 cases with interruptions, it meets them only twice, compared with four
times previously. The standard forecast command remains unchanged.

![Forecast error during 84 hours of missing measurements](../assets/prevision-index.svg)

**How does the fallback perform over a different period?** On the
[March and April 2022 holdout](../testing/prevoir46.md), each of the three methods passes only
one of the 28 cases. During outages, the new method reduces mean absolute
error in eight of fourteen cases compared with its predecessor. It widens
its intervals in thirteen cases. This holdout confirms the need to check
peaks separately.

From [January to March 2023](../testing/prevoir47.md), recalibration using 24 h of received
measurements reduces error during interruptions in 13 of 14 cases.
It meets all criteria in 11 of 28 cases, compared with 14 for its
predecessor on the same data. The [second test](../testing/prevoir47b.md) triggers recalibration
based on the observed delay in receipt. From October to December 2023,
only four of 28 cases pass all checks under this rule. During interruptions,
it improves on Prévoir 46 in 1 of 14 cases. In 16 cases there are too
few peak observations to draw a conclusion.

</details>
