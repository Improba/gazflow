# Persistent counting deviation during an index unavailability

A bank operator may examine flows and inventories even if an index is missing. The [engine](../../../back/crates/gazflow-study/src/surveillance.rs) retains its verdict, alarms, and suction recommendations. The [secondary calculation](../../../back/crates/gazflow-study/src/surveillance/meters.rs) signals a mass deficit to be verified. It validates no missing balance. A counting bias may produce the same signal as a loss.

## When measurements allow for comparison

The rule applies to the synthetic two-pipe bank, with flows and inventories measured separately from [mass indices](../../science/model/12-offline-estimation.md#mass-index). A declaration of an index is required. The calculation uses only the observations already received at the end of each minute measurement, five seconds after the minute ends. It ignores subsequent corrections to the stored inventory for the next closure. A treatment with more than 60 s delay renders the closure unusable. A late delivery to the reader preserves the diagnosis established at closure.

At each closure, the engine requires the following observations.

- The three local flows-entry, mid-point, and exit-are high-quality averages over the exact minute. The two inventories are point measurements of good quality. The five retained values are finite and non-negative. A backup inventory measurement may substitute for the primary one.
- At exit, the local flow must have the required reference case on the [indexless bank](../../science/model/12-offline-estimation.md#verify-a-delivery-with-a-buffer-volume). If a buffer is declared, its balance is mandatory. In the absence of a buffer, a third-party meter must be present if declared. Without these two devices, both local meters are required. A valid exit index does not exempt this secondary check.
- Any conflict detected on exit measurements, inventories, or indices interrupts the sequence for **both pipes**. An unexploitable index, for example after a drop, allows comparison with only flows and inventories. The expected demand and pressure never replace a missing measurement.

An unusable closure erases stored inventories and both persistence meters. Three acceptable closures are required to regain two consecutive intervals. The inventories from the first closure serve as the starting point. The calculation consults no loss label.

## Calculation and persistence

Over one minute, with flow rates q in kg/s and mass variations ΔM in kg between the previous and current closure, the engine computes

```text
r_amont = q_entrée − q_milieu − ΔM_amont / 60
r_aval  = q_milieu − q_sortie − ΔM_aval / 60
r_total = q_entrée − q_sortie − ΔM_amont / 60 − ΔM_aval / 60
```

The intermediate flow disappears from the global balance. The absolute bounds of the benchmark are summed without assuming statistical independence. The standard deviations from archive D01 do not participate.

| Residual | Absolute half-width h in kg/s |
| --- | --- |
| Each section | 2 × 0.025 + 2 × 0.5 / 60 = 1/15 |
| The pipe ensemble | 2 × 0.025 + 4 × 0.5 / 60 = 1/12 |

On each of the **last two intervals**, the following three conditions must be satisfied.

1. For the same section, the lower bound `r − h` strictly exceeds the guard R14 by 0.30 kg/s.
2. The global balance lower bound also exceeds 0.30 kg/s. A simple deficit shift between the two sections is therefore insufficient.
3. No local balance indicates an unexplained supply beyond the bounds. `r + h ≥ 0` is required for each of the two sections. Any numerical overflow in a local balance terminates persistence.

At the current closure, the section must still appear in `assessment.unobservable_sections`. At least one of its two measurement points must have the status `unavailable` in `register_checks` at this closure or at the previous one. The intermediate point is shared between the two sections. After a reset, an index may already be reusable while the main balance still lacks the previous inventory.

## Read the receipt and restart the journal

In a receipt `gazflow-shift-result/v1`, the optional field `meter_discrepancies` contains for each concerned section (`up` or `down`) the signed residual of the **current interval** (`residual_kg_s`) and its absolute half-width (`half_width_kg_s`). The field is omitted when no section meets the conditions. Its absence does not exclude a loss. Two simultaneous entries are possible. The section designates the measurements to be verified. It does not localize a leak.

The [SQLite journal](../../../back/crates/gazflow-server/src/shift.rs) uses the GFS2 format for new files. The version takes effect at the initial imprinting of the imprint chain. The signal is included in the cycle imprint and in the reception imprint. A replay reconstructs the sequences from the measurements at the original closures. An unknown format or an inconsistent chain results in a rejection, without attempting a previous format. These imprints are not signed.

A GFS1 log file preserves its historical calculation without secondary signals, including for the replay sequence. The control indicates this on error output. To compare a given input with secondary diagnostics, use a separate new SQLite file and retain the original. The in-memory snapshots of the engine also preserve their versions. Version 2 stores linepacks and both persistence counters.

The [read protocol](protocole.md) separates alarms, deviations, and losses without signal. It includes a shared bias from output instruments. Measure consistency does not guarantee source diversity. Tests do not allow concluding on performance over a real network.
