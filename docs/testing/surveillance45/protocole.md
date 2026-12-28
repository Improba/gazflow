# Verify flows using mass indices.

Written criteria prior to execution. The [initial case](../surveillance42/protocole.md) remains unchanged. For each minute closure in the twenty-minute case, preserve the actions and reception order. Provide the engine with no incident labeling. Maintain a guard of 0.30 kg/s, two confirmations, a five-second deadline, maximum absolute errors of 0.025 kg/s per flow and 0.5 kg per mass reading. Clocks are simulated.

1. Re-run the seven published cases without index. Require the same results.
2. For variants with late tampon measurement, missing inventory, or common bias, add three direct indices. Verify detection of downstream losses of 0.9 kg/s during minutes 1 to 3 and 6 to 8. Require correct localization without false alarms during the other fourteen minutes. Measure the first reception since the start of physical operation and since the first closure. The waiting minutes remain in the results.
3. Build new twenty-minute trajectories, on demand and with variable inventories, on the two trunk lines. Shift the losses and vary their intensity. Compare against equal observations with and without indices. Also count abstentions, losses without alarms, and ambiguous localizations. No exclusion of outage minutes.
4. Individually disable the inlet, the middle section, the delivery, and several paths at once. Test a delay of 1 ms beyond the deadline, a continuity break, and an extended bias at the index. An unavailability must remain visible. A common cause across all paths may remain indistinguishable from a loss.

No overall safety ranking. These trajectories are constructed balance cases, not representative of field defect frequencies.
