# B14 · Day with compression on the three complete networks

This acceptance test verifies an offline calculation over 24 hours and its cold replay. The studied flows and controls are synthetic. Public networks provide topology, boundaries, and machine maps. They do not provide any dynamic reference time series. A successful outcome neither qualifies a commercial designation, nor the preparation interface for a study, nor reservoir storage.

## Fixed inputs prior to calculations

The [Rust test](../../../../../back/crates/gazflow-io/tests/transient_day_active.rs) imports the three GasLib files from each network and checks their fingerprints against the service [cases](../../stations/service.md) and steady-state [comparison cases](../../stations/README.md). It preserves all nodes, pipes, stations, and valves. Controls and solicitations vary according to the table.

| Network | Base supply and demand | Nominal compression | Unavailability over 24 hours |
|---|---|---|---|
| 11 nodes, 11 arcs | [Service study](../../stations/gaslib11-service.json), absolute pressure of 6 MPa at entry01 | CS01 at 4,100 rpm and CS02 at 5,500 rpm, configuration 1 | CS01 group unavailable, bypass open, CS02 in service |
| 40 nodes, 45 arcs | 40% of the nominal flow rates, source_1 at 6 MPa absolute | Station 4 at 7,000 rpm, config_1 | Zero injection of source_2 |
| 135 nodes, 170 arcs | 40% of the nominal flow rates, source_1 at 6 MPa absolute | Station 2 at 5,000 rpm, config_1 | Zero injection of source_2 |

On networks 40 and 135, all other stations remain in bypass. The factor 0.40 and the speeds are assumptions intended to activate a machine during a positive transfer. On each network, a fixed pressure inlet provides the missing flow, including fuel. Unavailability is known before initialization. Each case starts from its own equilibrium. A failure step occurring during the day would require a separate test.

The service gas model has a normal density of 0.785 kg/m³ at 101 325 Pa and 273.15 K. The ratio of specific heats is 1.3. Line and ambient temperatures are 288.15 K, with a PCI of 50 MJ/kg for gas-driven equipment. Nikuradse friction, isothermal conditions, and no composition transport are assumed. Hourly withdrawal profiles are linearly interpolated, with s = sin(2πt/86 400). The nominal and unavailability cases multiply withdrawals by 1 + 0.01s. The peak adds 0.02 max(0, s), resulting in a 3% increase above base at 6 h. All other imposed injections remain fixed. TR-BDF2 with a prescribed time step capped at 300 s, mesh cells no larger than 2 km, and time step reductions are recorded.

## Control checks and report reading

The criteria are applied separately for each case.

* The initial state must be in equilibrium. Integration runs to 86 400 s with 24 hourly outputs and all accepted time steps detailed. The log retains time step reductions, extrema, and the final balance state even after a numerical stop.
* Each nodal pressure and each pipe maximum pressure is compared against SI bounds with a 1 Pa tolerance. Node, arc, and pipe flow rates use a tolerance of 10⁻⁶ kg/s. The `margins` field preserves, for each bound, the signed minimal margin and the first time it is observed, including the initial state. `failures` records the first occurrence of violations beyond tolerance. The table displays the smallest pressure margin across the entire network, combining all bounds.
* Commanded groups must produce compression with positive power, delivered flow rate, and fuel input. The station balance control at 10⁻⁶ kg/s distinguishes fuel drawn at suction from fuel drawn at another node. A motor warning, machine limit violation, incomplete coverage, or unexpected mode change results in rejection. The `balance.stations` field provides, for each limit, the minimal margin, unit, subject, observation, activation, and violation counters, as well as the time of the first violation on accepted time steps.
* The inventory is the mass of gas in the pipes. The check recalculates the sum of cell volumes multiplied by the average densities at both ends, with a relative tolerance of 10⁻¹⁰ for the summation. The signed cumulative balance from the engine is limited to 10⁻⁷ kg, as for the [daily profile](../../../../../back/crates/gazflow-io/tests/support/day_profile.rs). The difference between inventory variation and net flow integral must remain less than or equal to 10⁻⁷ kg plus 10⁻¹⁰ of the initial inventory. The absolute sum of residuals is published separately. The quadrature uses the density field from the calculation and the flow integral comes from the engine. It does not constitute an independent hydraulic trajectory.
* The report displays the last known inventory and the variation on the calculated prefix. Only a final time of 86 400 s allows speaking of a final inventory. Different inventories or demands preclude concluding on fuel savings. The benchmark sets no economic objective for inventory.
* The trajectory fingerprint is the SHA-256 of the serialized list of SHA-256 fingerprints from each tuple (time, accepted state, station reports), in chronological order of time steps. A replay compares the nine lines in full, excluding computation duration. An identical repetition of a rejected case preserves that rejection.

## Reproduction without manual editing of data.

Retrieve the [import corpus](../../../../../scripts/fetch-import-corpus.sh), then verify the [shared CPU budget](../../../../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization) before any calculation. In the backend container with limited resources, since `/app/back`, launch the first command, then execute the second command twice in separate processes. Capture both streams and preserve the status of each process, with a new log file per execution.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active
cargo test --locked --release -p gazflow-io --test transient_day_active active_day_matrix -- --ignored --exact --nocapture --test-threads=1
```

The long test continues the matrix after a rejection, then signals failure. Read the logs even in case of failure. From the root of the repository, with the paths to the two logs in `JOURNAL` and `REJEU`, launch the checks below. Omit `--replay` and its value for an initial diagnosis.

```sh
A=docs/science/validation/transient/b14
python3 -B -m unittest discover -s "$A"
python3 -B "$A/check_active_day.py" "$JOURNAL" --replay "$REJEU"
```

A reader code 1 indicates at least one rejection from the benchmark. A code 2 signals an unreadable log, an incomplete matrix, incompatible inputs, or a different replay. Any positive conclusion requires both Rust processes and the reader to complete successfully. The times include import, computation, checks, and fingerprints. They do not measure the D14 performance target.

The [station 4 verification](station40.md) locally recomputes the reflux and fuel on GasLib-40. It uses the suction pressure published by the benchmark as input.
