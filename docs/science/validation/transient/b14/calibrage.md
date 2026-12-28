# B14-BIS. Distinct steady-state search on 11 and 40 nodes

The [first campaign](journee.md) is rejected. The current filter preserves its topology, arc orientations, terminals, maps, gas composition, and hourly modulation. It examines control commands on cold steady states before fixing a new day. These points are neither trajectory target values nor measurements.

## Domain fixed before the 24-h search

- On day 11, CS01 compresses from `entry03` to `N01`, and CS02 from `N04` to `N05`. During unavailability, CS01 remains in bypass and CS02 in compression. The initial peak reached the upstream pressure boundary of CS02 and violated the minimum values at `exit02` and `exit03`. The supply pressure can be increased during unavailability to compensate for the loss of CS01. A proportional reduction of withdrawals and injections at `entry03` lightens the transfer without reducing `entry02`, which remains close to its minimum flow rate of 21.80556 kg/s. The source `entry01` at prescribed pressure balances the network, including fuel.
- On day 40, station 4 feeds `innode_4` from `source_3`. Station 5 remains in bypass at the outlet of `source_2`, even though this injection becomes zero. The pipe orientations remain as in the file. A negative flow in a reversible pipe does not make reversed compression admissible. The study preserves the five other stations in bypass and records signed flows for each station.

| Network and variant | Absolute pressure anchoring in bar | Factor applied to base flows | Speeds in tr/min | Settings |
|---|---|---|---|---:|
| Day 11, service | 59 / 60 / 61.5 | 1 / 0.98 / 0.96 / 0.94 | CS01 at 3,900 or 4,100, CS02 at 5,500, 5,200 or 4,900 | 72 |
| Day 11, unavailability | 60 / 63 / 65 / 67 / 69 | Same factors | CS02 at 5,500, 5,200 or 4,900 | 60 |
| Day 40, service | 60 | 1 / 0.95 on the initial 40% | Station 4 at 7,000, 6,500 or 7,500 | 6 |
| Day 40, unavailability | 60 | Same factors, except `source_2` is zero | Same speeds | 6 |

The combinations from the first campaign are included in each series as reference cases. The sieve checks 0 h, 6 h, then 18 h, with termination at the first rejection. The tip covers 1, 1.03, and 0.99 times the base withdrawals. Unavailability covers 1, 1.01, and 0.99. The nominal is a distinct loading on 24 h. The sieve at the three tip values does not prove its stability between points.

The [screening reader](screen.py) distinguishes commands that pass controls B14 from those that also exhibit a strictly positive pressure margin, a positive flow rate at both ports of active stations, an effectively maintained speed setpoint, and strictly positive margins for pumping, throttling, and power. The pairing enforces the same flow factor in both configurations and, for the 40, the same speed. Pairs are ranked by decreasing pressure margin, then by decreasing pumping margin. The lowest indices break ties. A strict absence of a pair triggers a separate declared search.

## Reproduction of the screening

In the limited Docker backend, with the same corpus as for the first campaign, preserve both flows and the test return code.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active \
  calibration::stationary_candidates -- --ignored --exact --nocapture --test-threads=1
```

Starting from the root, read the log with `python3 -B docs/science/validation/transient/b14/screen.py "$CRIBLE"`. The success of the search process confirms its coverage. It does not guarantee that a command satisfies the constraints.

## First screening at constant pressure

On December 17, 2026, 144 settings were examined. At the first rejection, the following controls are skipped and the candidate remains rejected. The [log reader](screen.py) confirms that no pair passes.

| Group | Settings | Valid departures | Three valid snapshots |
|---|---:|---:|---:|
| Day 11, service | 72 | 4 | 0 |
| Day 11, unavailability | 60 | 4 | 0 |
| Day 40, service | 6 | 6 | 3 |
| Day 40, unavailability | 6 | 6 | 0 |

On the 11th, the four service settings accepted at 0 h fail to resolve the peak state at 6 h. In derivation, index 56 (69 bar, factor 0.96, CS02 at 4,900 rpm) exceeds the pumping limit at 18 h with a margin of −1,358.69 J/kg. On the 40 under unavailability, the six conditions at 18 h fail cold on the adiabatic efficiency of the group.
4. This finding is consistent with an integration reaching 24 h from the initial state. A failure in isolated steady-state resolution does not prove the infeasibility of the trajectory.

## Second screening, support pressure

This sieve retains the bounds, the load profile, and the compression domain from the first. The Newton tolerances from step 11 are reduced to 10⁻¹⁰ for the relative residual and 10⁻¹³ for continuity in order to examine the cumulative balance with higher precision. The balance acceptance threshold remains at 10⁻⁷ kg. The solver settings from step 40 remain unchanged.

- On step 11, the study covers 550 in-service settings and 250 in-derivation settings. The five factors range from 0.94 to 0.98 in steps of 0.01. The ten service speed pairs and five remaining derivation speeds are listed in [the sieve](../../../../../back/crates/gazflow-io/tests/support/b14_calibration.rs). The initial anchor varies in steps of 0.5 bar from 56 to 61 bar in-service and from 65 to 69.5 bar in derivation. Subsequently, in steps of 0.25 bar, pressure can decrease from 0 to 1.5 bar at −1% load demand, increase from 0 to 1.5 bar at +1%, and from 0 to 4 bar at +3%. Values at 70 bar or above are excluded.
- On 40, 33 configuration settings combine eleven fixed pressures from 55 to 65 bar per 1 bar step and three speeds of the station 4, 6 500, 7 000 or 7 500 tr/min. The factor remains at 1 for the initial 40 %.

Launch filter `calibration::pressure_controls` instead of `calibration::stationary_candidates`, then read the new log with `python3 -B docs/science/validation/transient/b14/pressure_screen.py "$SOUTIEN"`. The three or four demand levels must all have compatible pressure. The reader imposes a pressure that increases or remains constant with demand and follows the same classification rules as for the first sieve. Step 40 explicitly maintains the same pressure in both configurations. Intermediate time horizons are calculated by linear interpolation of pressure as a function of demand factor, followed by linear interpolation of nodes in time. These anticipated setpoints do not imply any closed-loop control. The unavailability never triggers the +3% level.

### Selection and reading controls for both campaigns

The reader of the second sieve requires the 866 indices and rejects repeated combinations. It reconstructs the expected pressure steps at each level, including the exclusion of 70 bar. It rejects premature shutdown, omission after a first success, or continuation after a fully rejected level. The presence of an admissible steady-state point at each level is insufficient if no sequence of increasing or constant pressures connects them.

The logs from the [first campaign](journee.md) retain the prefix `B14`. Separate day logs carry the prefix `B14-BIS`. Steady-state logs alone never constitute a day. The [distinct days reader](check_calibrated.py) adopts the numerical criteria from the first campaign and checks the list of commanded groups and the control identifier. On days 11 and 40, nominal and peak commands coincide under given demand modulation. On day 11, a bypass allows pressure and velocity changes while maintaining constant flow rate factor. On day 40, only source 2 injection is shut down due to unavailability, under nominal demand modulation.

The logs from the six studies of 11 and 40 are read with `--scope pair`. Those from the three studies of 135 are read with `--scope 135`. By default, nine tests are required. A cold replay requires new processes and new logs. The comparison is performed on complete lines after excluding computation time. From the repository root, execute the following checks by replacing the variables with local paths.

```sh
A=docs/science/validation/transient/b14
python3 -B -m unittest discover -s "$A"
python3 -B "$A/check_calibrated.py" "$PETITS" --scope pair
python3 -B "$A/check_calibrated.py" "$GRAND" --scope 135
python3 -B "$A/check_calibrated.py" "$PETITS" "$GRAND" --replay "$REPETITS" "$REGRAND"
```

Reader code 1 indicates at least one rejection. Code 2 signals an incomplete, inconsistent, unreadable log or a different replay. Any positive conclusion on the matrix requires all nine cases, two successful Rust executions per group, and a complete reader with zero replay.

## Local file of the nine distinct studies

The [V2 Generator](../../../../../back/crates/gazflow-io/tests/support/b14_profiles.rs) implements the same initial conditions and setpoints as the benchmark. It reconstructs the schedule from the 25 pressure values and each withdrawal profile. It rejects any unrepresented command, including variable injection, event, or incompatible transition. Each study carries its own model, tolerances, network revision, expected compression groups, and candidate identifier. The description specifies the setpoints and does not pre-judge the engine outcome.

To generate the file within the limited backend container, mount a local directory for writing on `/resultats`. The destination file must be nine in number. Preserve the file and its fingerprint outside the repository.

```sh
GAZFLOW_B14_BIS_OUTPUT=/resultats/journees-bis.b14 cargo test --locked --release \
  -p gazflow-io --test transient_day_active b14_profiles::export_active_studies \
  -- --exact --nocapture --test-threads=1
```

Format `gazflow-active-day/v2` is distinct from the first campaign. A successfully prepared file confirms controlled inputs. Daily operation, margins, and replay always require the computations described above.

V2 is reserved for the three networks derived from public sources whose fingerprints are verified at import. A rejection of preparation for case 135 arises from the benchmark and remains in the matrix. A different training hypothesis would alter the network, its revision, and the proof status. A potential derived test requires a distinct designation, a unique fingerprint, and a separate report. It cannot replace a rejected reference case either in the V2 file or in the count of the nine studies.

## Fixed choices prior to new days

On December 17, 2026, the second steady-state sieve yielded the following results. The ranking of case 11 precedes any transient calculation for these new orders.

| Network | Configuration | Tests | Valid departures | Strict settings |
|---|---|---:|---:|---:|
| 11 | service | 550 | 39 | 28 |
| 11 | Derivation of CS01 | 250 | 41 | 38 |
| 40 | service | 33 | 30 | 24 |
| 40 | Unavailability of source 2 | 33 | 33 | 0 |

**Network 11.** Among 211 acceptable pairs, the first in ranking is pair 237 in service and 66 in derivation. Pair 237 and 67 share the same two minima. The index rule places it in second position. The pressures below are absolute in bar, and the base flows are multiplied by 0.95, except at `entry02`. The values of the two margins are minima over only the selected steady-state states.

| Index. | CS01 in tr/min | CS02 in tr/min | −1 % | Base case | +1 % | +3 % | Pressure (Pa) | Pumping (J/kg) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 237 | 4 000 | 5 100 | 58.25 | 59 | 59.5 | 61 | 108 507.90 | 133.91 |
| 66 | Derivation | 4 900 | 67.25 | 68 | 68.75 | Not applicable | 125 000.00 | 1 710.42 |

**Network 40.** The second steady-state sieve produces no strict pair. The 33 tests under source unavailability fail at −1% during evaluation of the adiabatic efficiency of station 4 at cold. Thus, they have no calculated pressure margin at this level. The zero injection at `source_2` is at its allowable lower bound, and the 33 departures respect this bound. The sieve requires strictly positive margins for pressure and operating regimes of active groups. It maintains a tolerance of 10⁻⁶ kg/s on flow bounds, including at the unavailable source.

The index 16, at 60 bar and 7,000 tr/min with 40% of the nominal flow rates, is carried forward as a reference case from the first campaign. A test exactly compares the conditions, the serialized schedule, and the options between the two versions. This reference case adds no pair to the sieve. The distinct diagnostic `calibration::outage_40_from_initial` starts from equilibrium at 0 h to separately initiate resolutions at 6 h and 18 h, without altering controls or initializing days with a subsequent state. During the first transient campaign, the 864 steps of the 40 case maintained the required speed, with minimum outlet flow rates of 63.09216 kg/s and fuel flow of 0.141863 kg/s. Minimum reserves were 32,912.95 J/kg during pumping, 7,818.11 J/kg at throttling, and 1,497,432.61 W in power output. The rejection of the initial equilibrium remains recorded for this first version.

In the limited Docker backend, run the standard tests, then each filter separately with a new log. A rejection is expected on the public reference case 135 and must be read in its report.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active
cargo test --locked --release -p gazflow-io --test transient_day_active \
  calibration::outage_40_from_initial -- --ignored --exact --nocapture --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active \
  calibration::days_11_40 -- --ignored --exact --nocapture --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active \
  active135::days_135 -- --ignored --exact --nocapture --test-threads=1
```
