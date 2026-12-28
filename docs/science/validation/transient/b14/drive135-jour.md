# Network derived from 135, three days with synthetic law on CS2

This sensitivity experiment exclusively concerns a memory copy of the network. The two public matrices B14 and B14-BIS remain rejected on 135. Their command files, training coefficients, and [power proofs](power135.md) are preserved. Success here neither validates the actual training nor a day on the public network.

## Selection prior to integration

The [hypothesis filtering](commandes135.md) has produced 30 records. The first common candidate is 11, with cold balance in operation and unavailability, at one parcel per pipe and within 2 km. The candidate and the settings below are fixed for the remainder of the experiment.

| Object | Identity |
|---|---|
| Public network verified before copying | `8ad00a5844050f5a129b01439edeba835d613c2f136888bf4afab5a3fa87d4b5` |
| Synthetic network simulated | `d175a3627b57001d9939069f8e18b92194fbf4474a39fadf0d8b35b49e373353` |
| Marker for each line | `B14-DERIVED135` |
| Candidate reserved for this copy | `synthetic-CS2-11` |

The consumption coefficients of `drive_2` evolve from (0.01, 0, 0) to (0.3, 0) in the copy. The chemical power is three times the shaft power. The PCI remains at 50 MJ/kg. The other 28 stations remain in derivation with their public law. The benchmark checks both fingerprints after construction and rejects applying derivation twice. Pressure, flow, machine, inventory, convergence, and signed balance controls (limited to 10⁻⁷ kg) are those of the [day B14](journee.md). There is no change in precision for these three calculations.

The only station commanded for compression is `compressorStation_2`, configuration `config_1`, at 61 bar absolute at the discharge. `source_4` remains at 50 bar absolute and provides the complementary flow. The other injection rates in kg/s are 28.6, 49.6, 28, 79.6, and 119.6 at sources 1, 2, 3, 5, and 6 respectively. During unavailability, source 2 provides zero and source 5 provides 129.2 kg/s from the outset. The 99 withdrawals each amount to 40% of the [nomination](nomination135.md) prior to modulation. The base withdrawal total is 345.4 kg/s. Hourly modulation of ±1% at nominal and unavailability, with a peak at +3% at 6 h. The maximum mesh length is 2 km, with TR-BDF2 and a time step capped at 300 s.

## Independent measurements and checks

The [Rust test](../../../../../back/crates/gazflow-io/tests/support/synthetic_days.rs) preserves the recalculated inventory by integrating densities, the cumulated net mass input via the scheme, and the signed residual, both at the origin and at each accepted step. It records the six injections, the extrema of the 99 uniform withdrawals, the local flow rate at `sink_71`, the flow rate at the inlet of `pipe_125`, the delivered flow rate, the active law of CS2, the machine, and the turbine. The log of each case also retains the extrema and coverage of balance B14, the margins of all bounds, the reasons for rejections, and the fingerprint of the states.

The [reader](check_drive135_days.py) compares the first point against the steady-state triage on the same cell. It reconstructs the demand at each step by hourly interpolation. A tolerance of 10⁻¹² kg/s on the prescribed demand takes control of the naming check. Imposed flows do not constitute delivery measurements. For each observation, it verifies these additional relations.

* The difference between recalculated inventory and initial inventory, reduced by the integrated flow, agrees with the accumulated residual at 10⁻⁷ kg plus 10⁻¹⁰ of the initial inventory, within a tolerance. The extrema outside the initial state must recover the balance of only accepted steps with a relative summation precision of 10⁻¹⁰.
* For the single machine, the shaft power must recover the product of the mass flow rate by the head divided by the efficiency. The turbine must declare this power and a triple chemical input. The reader preserves the triage tolerances, 10⁻⁹ relative or 10⁻⁶ W absolute. Flow and fuel controls remain at 10⁻⁶ kg/s.
* Pipe 125 is oriented from `sink_71` to `source_4`. The negative of the flow at its first port must equal withdrawal 71 plus CS2 delivery plus its fuel input. The draw is taken at the suction. It is already included in the inlet flow of the station, and thus the ratio declares no external fuel node. At equilibrium only, source 4 must supply 40 kg/s plus fuel input. Imposing this equality in transient mode would ignore the pipe inventory.
* When the setpoint is active, the discharge must reach 61 bar with a precision of 1 Pa. Active limits and violations remain recorded.

This check uses observations published by the engine. It does not independently recompute the hydraulic integration or the flow rate quadrature between time steps. A stop leaves the last observed state, without a final daily linepack.

## Launch in two phases

Resume the log from the [derived tri](commandes135.md) identified by `TRI`. Starting from `/app/back` in the limited container of the benchmark, execute the first command, then the second command twice in separate processes. Preserve the full status and stderr flows in two new files `N1` and `N2`. Each JSON line may exceed 400 kB.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::synthetic_days::separate_network_and_controls -- --exact --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active active135::synthetic_days::nominal -- --ignored --exact --nocapture --test-threads=1
```

From the repository root, check the logs, even in case of rejection.

```sh
A=docs/science/validation/transient/b14
python3 -B "$A/test_drive135_days.py"
python3 -B "$A/check_drive135_days.py" --screen "$TRI" --nominal "$N1" "$N2"
```

After successful execution of the nominal test and its replay only, execute the following pair twice from `/app/back`, with the same limits, and preserve the stderr flows `PO1` and `PO2`.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::synthetic_days::peak_outage -- --ignored --exact --nocapture --test-threads=1
```

From the root, check the entire suite.

```sh
python3 -B "$A/check_drive135_days.py" --screen "$TRI" --nominal "$N1" "$N2" --others "$PO1" "$PO2"
```

The reader compares each complete line excluding the computation duration. A code 0 assumes identical copy and accepted result on the provided scope only. A code 1 signals a numerical or scientific rejection. A code 2 signals missing, inconsistent, or differing replay evidence. Preserve failures without adjusting assumptions about observed daily data.

## Results from two passes per variant

The reader accepted the nominal pair before the other two days. The six integrations reached 86 400 s in 288 accepted steps with no rejection. The 289 records per case include the initial equilibrium. The three line pairs are identical except for the computation duration. The smallest pressure margin is 2 001 325 Pa in each case, with the upper bound of `innode_1` achieving this margin at the start. The table presents the total linepack in pipes and the net mass input, including fuel, in the balance.

| Variant | Initial inventory, kg | Final inventory, kg | Net integrated flow, kg | Signed residual, kg |
|---|---:|---:|---:|---:|
| Nominal | 207 760 789.379 | 207 785 035.457 | +24 246.078 | −1.522 × 10⁻⁹ |
| Peak | 207 760 789.379 | 207 679 426.062 | −81 363.317 | +6.376 × 10⁻⁹ |
| Unavailability | 207 758 591.453 | 207 782 817.730 | +24 226.277 | +1.226 × 10⁻⁸ |

The following flow bounds include the start. They describe station 2, which is the only compression station.

| Variant | Minimum and maximum delivered flow, kg/s | Minimum and maximum fuel flow, kg/s |
|---|---:|---:|
| Nominal | 36.268308 to 37.221027 | 0.070204 to 0.072141 |
| Peak | 36.511111 to 38.614312 | 0.070696 to 0.074996 |
| Unavailability | 36.268404 to 37.220576 | 0.070204 to 0.072140 |

The peak load consumes 81.36 t of the pipe inventory while the nominal case replenishes 24.25 t. The compensation for unavailability shifts injections from the initialization phase and alters the initial inventory. Therefore, these days neither demonstrate the physical repeatability of a sequence of peaks nor show a fuel saving with a common final inventory level.

| Variant | SHA-256 fingerprint of accepted states and station ratios |
|---|---|
| Nominal | `903324e52b56276bda7c895033d97cd2d1e3c387e5cb6e47cc3c5258d79f1125` |
| Peak | `3eb753ada0970441ebad28ef7e4e3f8f85898d3539dcfc0446b9ed291e4b5f53` |
| Unavailability | `e466c10c6efc76ddf0d17b36f5bda10a46ebc192710d5a57537e6a42f54d6586` |

These results pertain only to `synthetic-CS2-11`, with `drive_2` modified. The public energy assumptions and rejections on the two original matrices remain unchanged.
