# F1 · Design office route duration

## Protocol fixed on December 17, 2026, prior to the first test

What duration does an engineer observe when sequentially opening nominal, point, and unavailability profiles, launching calculations, downloading each dossier, and verifying its replay? The first measured path covers GasLib-11, 40, and 135. The nine cases are from the [active day](../science/validation/transient/b14/journee.md). Flow rates and controls are study assumptions. Each calculation starts from its own equilibrium. A rejection or stop remains in the report.

Thresholds are provisional internal objectives for an offline test on a shared workstation. They remain to be validated by a user. The timer starts before page opening, after service startup, with pre-existing files and networks. It stops after verification of the three replayed dossiers for a network. Data preparation time and engineer’s reflection are excluded. A second process, starting with an initially empty base, controls each ZIP. Its cost is reported separately.

| Measurement | Target per test |
|---|---:|
| From calculation click to result presentation, by variant | Up to 60 seconds |
| Calculation, retrieval of the dossier, replay in the browser, and comparison, three variants of the same network | Maximum 360 seconds |
| Replay of a dossier by the second service, outside the previous budget | Up to 60 seconds |

The common ceiling is four processors: two for the services and two for the browser, proxy, and controls. The services never run two simulations simultaneously. Build the engine in release profile, use the same binary on both databases, and record its version. The reference case without a second service or with an aborted study does not conclude that deadlines have been respected. For a complete path, it is also necessary to examine the entire set of rejections and physical discrepancies from [bench B14](../science/validation/transient/b14/journee.md), including negative margins and final linepack.

These are end-to-end observations on a fixed scenario. Measurements must be repeated to assess their dispersion. The two-second distinct threshold applies exclusively to the hydraulic integration of the reference case D14 with its own assumptions. No reference duration from SIMONE is available for these paths.

## Compare the nine paths from the bench

Keep the original file, the two Rust logs for the same cases, and the complete output of `scripts/test-b14-browser.cjs` with the second service configured. Use only completed commands and distinguish a study rejection from a campaign interruption. From the root of the repository, execute the following command.

```bash
python3 -B docs/science/validation/transient/b14/f1_report.py \
  "$GAZFLOW_B14_FILE" "$PREMIER_PASSAGE" "$REJEU" "$NAVIGATEUR" > rapport-f1.json
```

The reader recalculates thresholds from observed durations, verifies distinct identifiers on each database, and requires a fingerprint for each ZIP, including for rejected studies. The browser compares requests against the loaded file and then results against the two rejections, step by step. The reader aligns the network, any setting, status, balance, number of steps, horizon, and final linepack from the Rust calculation. The inventory convergence tolerance reuses that of the B14 control closure. The signed balance retains its own limit of 10⁻⁷ kg. The two bench logs must match except for duration. Fingerprints identify files but do not certify the origin of their declarations.

Error code 2 indicates an incomplete or inconsistent submission. Error code 1 accompanies a report containing at least one rejection, a discrepancy, or a delayed item. Error code 0 requires nine results that pass these checks. The additional criteria of F1, including independent review and other physical domains, remain to be examined separately.

## Retain the deliverables to be submitted.

To truly preserve the actually uploaded ZIP files, specify a new and private directory in the `GAZFLOW_B14_ARCHIVES` environment variable before the browser acceptance test. The program writes the three network folders after measurement. Each folder name derives from the `zip_sha256` field in the log, followed by `.zip`. An existing file interrupts the copy operation. The report provides correspondence with the network, the variant, and the calculation identifier. The folders contain the study inputs and remain outside the deposit.

For GasLib-40, the same option preserves the JSON body of each exported result already received by the browser. After timing, the log associates to each variant and calculation identifier the two fingerprints of the ZIP and the result on a line `F1-EXPORT`. The result name uses `export_sha256` followed by `.json`. The station's control can thus re-read the archived steps without re-invoking the solver. These results contain network data and remain with the ZIP files in the private directory.

## Compare the flow to the export.

The browser counts the received steps on the calculation flow and compares the terminal frame to the HTTP export from the same execution. The check covers identity, units, fingerprints, status, possible reasons, coverage, balance, summary, and diagnostics. It stores the result in `terminal_matches`. A missing, duplicated, or inconsistent frame prevents concluding agreement, including for a rejection without status. This check does not compare individual values of intermediate frames. The check of the two rejections focuses on the complete published trajectory.

## First run on December 17, 2026

Both services used the same binary in release profile with IPOPT, with SHA-256 fingerprint `8c40cf5c189548a45445c4eae9a0d4622e0f158e455820061040532cb4d50439`. It originated from an integration copy without Git revision in the archives. The original configuration file carries fingerprint `f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512`. Both services had the same two cores, as well as the same controls and browser for the other two. The second base, initially empty, was used for the nine cases. The startup of the service, preparation of components, and handover to a colleague are not timed.

| Network | Duration of the three variants on the first service | Longest restart on the second service | Variants conforming to the benchmark |
|---|---:|---:|---:|
| GasLib-11 | 11.07 s | 2.07 s | 0 out of 3 |
| GasLib-40 | 18.60 s | 2.55 s | 3 on 3 |
| GasLib-135 | 3.78 s | 0.31 s | 0 out of 3 |

The maximum click-to-display delay on the 40 is 3.27 s. All three variants meet internal objectives on this path. The observed times on the 11 and 135 include rejections at startup. A rejection does not invalidate the full-day delay. The signed balance for the two completed days on the 11 exceeds the threshold, with an additional pressure deficiency at peak. The 11 in unavailability and the three variants of 135 accepted no steps.

The number of frames and the final frame match the exports for the nine cases. Both rejections reproduce their published trajectories, including rejections. The comparison against the Rust benchmark is limited to the observables defined above. The fingerprint of only the benchmark boundaries does not match that of the API inputs, which also include initial conditions, closure, and duration. The supplementary check of [station and outputs](../science/validation/transient/b14/station40.md) reconciles the three ZIP files and exports from the 40. The overall acceptance remains open.
