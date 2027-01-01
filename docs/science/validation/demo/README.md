# Reproducible demonstration of study folders

Test A10 verifies three `gazflow-study/v1` folders via API v2. The source server computes and exports each folder. A second server, equipped with an empty database and catalog, imports the ZIP, reconstructs the network, and recalculates the transient. Both installations use the same binary. Local identifiers change, yet the complete hydraulic result must remain identical.

| Folder | Inputs | Schedule and delivery |
|---|---|---|
| `gaslib11-jour.zip` | `nomination_jour`, two bypassed stations, fixed controls from reference case G20 | 1,800 s duration, implicit Euler with fixed time steps of 300 s, one cell per pipe, all time steps published |
| `gaslib11-pointe.zip` | `nomination_pointe`, two operational stations, fixed configurations and speeds from reference case G20 | Same schedule as the day. Verification of operating mode and positive flow rates at both stations |
| `odre-centrales.zip` | Public hourly profile of power plants from March 14, 2025, applied to fictitious pipe A02 | 24 hours in steps, implicit Euler with fixed time steps of 60 s, mesh size of 1,000 m, hourly outputs |

Two GasLib-11 cases verify the calculation under fixed controls and the cold restart. Nomination flows remain constant during these runs. For the peak at `exit01`, the report examines the lower nominal boundary of 4,701,325 Pa absolute. The margin at this point is 27,678.95 Pa. The network-only boundary is 4,000,000 Pa absolute, and the margin at the same point is 729,003.95 Pa. The transient view uses network boundaries. The ZIP folder replays hydraulic conditions. Also preserve the nomination and the report to verify delivery requirements.

The ODRÉ case is used to control the reduction of outputs over a day. Its flow is derived from a public consumption series. Pressures are computed on a fictitious pipe. [Corpus and proof A02](../../../testing/corpus/synthetic/odre/README.md)

## NoVa front reference case

The separate test `capture-nova` reuses the options from the **Studies** screen. It selects **G20, pure methane**, a suction coefficient of 1, and the option **Respect Nominal Flows**. For each station, the origin search examines the study command and the forced bypass. Its start at 60 bar absolute on `entry01` serves as an initialization of the search. The transient phase uses the absolutely verified pressure from GERG direct and the published commands in `outcome.replay_controls`.

| Fixed reference | Imposed pressure at `entry01` (Pa absolute) | Verified pressure at `exit01` (Pa absolute) | SHA-256 of the controls |
|---|---:|---:|---|
| Day | 6 251 734.007 | 4 972 627.576 | `81a753e584cd1d3fd2ca0925375c3c001e85bbb7a5a8392a9708556a47d62c87` |
| Peak | 6 383 497.681 | 4 729 003.950 | `f4cb08d10ae7ab058c9defe2d74ef6cdd890d8c30b35f942f2a6aac9514dca6e` |

The fingerprint is computed on the JSON object `controls` encoded in UTF-8, with sorted keys and no separator spaces. References preserve integer values, XML file references from the front-end, and NoVa margins along with their tolerances. At peak, the commands place both stations in configuration `1`. They impose respectively the speeds of `T_CS2_M4` (58.988345 s⁻¹) and `T_CS2_M4_2` (71.779637 s⁻¹). The reference steady-state fuel value is 0.436111 kg/s. For the day, both commands are `forced_bypass` and the fuel is zero. [Day reference](commandes/gaslib11-jour-commandes.json) · [Peak reference](commandes/gaslib11-pointe-commandes.json) · [Original demo](../nominations/README.md#gaslib-11-demonstrations-in-the-interface)

## Execute acceptance test

Use Python 3.10 or later from the repository root. Launch two servers A08 with the same binary. The source server is equipped with the GasLib-11 corpus installed by `scripts/fetch-import-corpus.sh`. The destination server starts with a distinct database and an empty data directory. The IPOPT coupling is required for the separate NoVa test. Transient replays read the fixed commands and proceed directly to hydraulic integration.

Verify the original demo and generate new references if necessary.

```sh
python3 scripts/validate-demo-studies.py capture-nova \
  --source http://127.0.0.1:3001 --output /tmp/gazflow-a10-capture
```

Perform the production and replay acceptance test using the documented references.

```sh
python3 scripts/validate-demo-studies.py verify \
  --source http://127.0.0.1:3001 --destination http://127.0.0.1:3002 \
  --output /tmp/gazflow-a10
```

Use `--commands /tmp/gazflow-a10-capture` to validate another explicit capture. The `--case jour|pointe|odre` option allows isolating a test case. Use a new destination database on each invocation. Three successful ZIP files and the report `recette-a10.json` are generated in the output directory. A divergence in a case is recorded and results in a non-zero exit code. The other cases remain evaluated.

## Checks and scope

- The script verifies the SHA-256 hashes of the ZIP components, the integrity of the accepted schedule, and the published timestamps. It requires an HTTP 400 rejection after modifying a component in a copy, without a new calculation identifier. It compares the regenerated folder on the second server with the results from both servers, including active constraints, published margins, and the overall balance. The local identities for calculation and network are verified separately.
- The three initial requests are time-relative. The folder fixes the UTC date at publication. The replay must reproduce this date and its origin exactly. The comparison verifies this origin before reporting it on a copy of the initial response. An invalid or different schedule and any difference in results remain blocking.
- The station limits and margins are controlled in detail for the published time steps, fully implemented for GasLib-11. The NoVa nomination margins apply to the steady-state reference station. The report provides the pressure difference between this reference and the maintained level, as well as the transient margin observed at the low ends of the drawdowns. Since [B06](../stations/b06.md), the acceptance test compares the extrema of outlet flows and fuel, operating modes, constraint minima, and their dates during the full sweep. It also controls normalized extrema and margin coverage.
- The ODRÉ pipe uses explicit isothermal storage and is computed in complete outputs followed by hourly outputs on the same schedule. The downstream pressure sweep must recover the accepted maximum at 7,260 s, exceeding the hourly maximum. The hourly archive contains the complete accepted schedule and the overall balance. This downstream maximum is verified along the full trajectory, as the nodal pressure balance applies to all nodes. The acceptance test also compares the overall balances from the two restorations.
- GasLib-39 falls under the separate diagnostic A04. The ten nominations share a network with six terminals at zero bar (`pressureInMin`). Reading stops at `CV_E.pressureInMin` before any calculation. [GasLib-39 Import Diagnostic](../../../testing/corpus/README.md#gaslib-39-boundary-zero-diagnosis)

## Sensitivity to an omitted storage law

On solver `99ea132a`, the [power plant profile](../../../testing/corpus/synthetic/odre/README.md)
gave different accepted-step peaks with otherwise identical settings.
The table reports the first maximum of the downstream absolute pressure.
The final column subtracts the highest hourly value within each run.

| Storage | Peak time (s) | Pressure (Pa abs) | Hourly shortfall (Pa) |
|---|---:|---:|---:|
| Unspecified, resolved to thermal relaxation | 7,230 | 5,008,334.605 | 8,334.853 |
| Explicitly isothermal | 7,260 | 5,007,245.593 | 7,245.841 |

The second row reproduces the historical A02 conditions and the unchanged
A10 requirement. The first records the failed replay when the request
inherited the application default. The difference is between numerical
experiments with different storage laws. ODRÉ supplies demand only, so
neither row measures pressure accuracy on an operating pipeline.

## Automated acceptance test

The following command starts two processes within a temporary container. The second process has an empty catalog and its own SQLite database. Ports 3001 and 3002 remain internal to the container. The server reads the variable `GAZFLOW_PORT` and defaults to port 3001. On a clean revision with GasLib-11 data installed, run from the root of the repository.

```sh
mkdir -p /tmp/gazflow-demo
GAZFLOW_BUILD_REVISION="$(git rev-parse HEAD)" docker compose run --rm --no-deps -T \
  -v /tmp/gazflow-demo:/evidence back sh /app/scripts/demo-studies.sh /evidence
```

The [local nightly suite](../../../testing/README.md#hosted-budget-and-local-suites) preserves the report, the three folders, and the reference cases obtained through the separate NoVa search. The replay command uses versioned commands. It rejects the work package if the result diverges between installations, if a corrupted folder is accepted, or if a minimum suction boundary is violated over the six GasLib-11 time steps. On the first run, the smallest tip margin is 27,678.95 Pa at output `exit01`. This margin is specific to the demonstration instance and maintained for thirty minutes.

## Source folders

Comments in the ZIP files of this acceptance test indicate credits. The six server components and their fingerprints are preserved identically.

- [GasLib-11](https://gaslib.zib.de/), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). © 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt, University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin. Gas network translated into JSON SI. Demonstration instances and their commands are specific to GazFlow. Schmidt et al., [GasLib, A Library of Gas Network Instances](https://doi.org/10.3390/data2040040), Data 2(4), 40, 2017.
- [ODRÉ, combined-cycle power plants](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/), producer cited in the [manifest](../../../testing/corpus/synthetic/odre/manifest.json), [Open License 2.0](https://www.data.gouv.fr/pages/legal/licences/etalab-2-0). Hourly profile of power plants from March 14, 2025, extracted on December 16, 2026, normalized and applied to a fictitious pipe with an average demand of 12 kg/s.
