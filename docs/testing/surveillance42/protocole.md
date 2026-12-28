# Criteria before the 21 December 2026 test

The [initial reference case](../surveillance40.md) remains unchanged. Two distinct runs invalidate its assumptions. Times are simulated in UTC. Absolute bounds, the 0.30 kg/s guard, the two confirmations, and the 60 s cadence remain fixed. No control command is issued from the benchmark.

## Producer and receiver interruption

On the thirty-minute period with third-party metering, terminate the process after receiving minute 11 before approval. Restart with the same log, resend the message, then approve it. Verify 30 unique received messages in order and on the date of first reception, the exact prefix restoration, the expiration of a pending proposal after more than 60 seconds, the rejection of a different archive, a truncation, and a corrupted document. A terminated transaction must leave no partial result. The restart process must not re-solve previously recorded cycles. The first reception and its approval must be recordable separately.

## Diversity of instruments

On the [counterexample from twenty minutes](../surveillance40.md), the three terminal meters remain unable to distinguish two causes. Add a third-party buffer with inventory measured at both ends of each interval and with average consumption flow at its outlet. Assume bounded errors of 0.5 kg and 0.025 kg/s, respectively. Test inventory variations in both directions. No label, no future estimate, no instantaneous flow substitution. Aim for two detected losses out of two at the second interval, zero false alarm minutes, and abstention if the third-party balance contradicts the meters. Remove an inventory, delay a measurement beyond 5 seconds, and inject a bias affecting the new balance to demonstrate remaining limits.

On the thirty-minute period with failure, also verify two redundant inventory paths. Compare detected losses, ambiguities, and abstentions against the option with third-party metering. Distinguish an additional information from an improvement in the calculation. The results constitute design tests.
