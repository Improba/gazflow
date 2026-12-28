# gazflow-study/v1 package

The package describes the inputs and conditions of a transient calculation, the actual integration schedule and a separate publication record. Both examples are synthetic test data. Neither represents measurements or an engine replay. This file contract is independent of HTTP transport.

## Verification

Run the following from the repository root with Python 3.10+, PyYAML and jsonschema 4. CI uses the OpenAPI test dependencies.

```sh
python3 -m unittest discover -s docs/contracts/study-v1
python3 docs/contracts/study-v1/check.py docs/contracts/study-v1/nominal
python3 docs/contracts/study-v1/check.py docs/contracts/study-v1/interrupted
python3 docs/contracts/study-v1/check.py --schema > /tmp/gazflow-study-v1.schema.json
```

The validator rejects missing files, symbolic links to package files, duplicate keys, nonfinite numbers, inconsistent schedules, unknown versions and incorrect fingerprints. The command also accepts a [gazflow-export/v2](../../architecture/export-contract.md) file, checks its structure and returns `replayable: false`. It does not reconstruct inputs from published results.

The standalone schema generated with `--schema` validates an object containing all six documents keyed by filename. It combines `schema.template.json` with [API v2](../openapi-v2.yaml) definitions from the same commit. Fingerprint and time ordering checks remain in `check.py`. Keep the resolved schema for the study revision. Any incompatible change will require another contract version. The validator neither checks physical feasibility nor executes files.

## Files and scope

| Required file | Contents |
|---|---|
| manifest.json | Version and SHA-256 hashes of the five files below. Names are fixed and exclude external paths. |
| network.json | Calculation network normalized to the Network v2 type. Modifying equipment changes the network fingerprint. |
| scenario.json | UTC origin, source, transformation assumptions, SI units, explicit v2 request with resolved mesh. Absolute pressures, normal reference conditions in model_options, profile and initial state from steady-state conditions or supplied values. Conditions and events retain setpoints and configurations. |
| engine.json | Source revision, Cargo.lock fingerprint, profile and features. If the binary cannot be identified, binary_sha256 is null and executable identity cannot be asserted. |
| calendar.json | Required step endpoints (output_times_s) and actual accepted steps, in seconds from the origin. Lists are strictly increasing and exclude the initial zero. Calculation status is independent of publication. An interruption preserves the completed prefix and reason. |
| publication.json | Filter, actual publication times and publication status. A failure leaves a strict prefix and a reason. The requested filter retains requested step endpoints already reached and the final time if reached. |

Expand presets before archiving. Exclude local network IDs and HTTP transport mode. When converting from v2, remove any initial zero from the list of required endpoints. Do not infer the accepted schedule from published steps alone. Both calculation and publication status must come from the run itself.

### Reading earlier versions

The server first verifies the fingerprints of the received files. It then interprets options omitted from the archived request according to the conventions in effect at the time.

| Missing field | Legacy package | New HTTP request |
|---|---|---|
| `model_options.pipe_storage` | `isothermal` | `thermal_relaxation` |
| `solver_options.composition_coupling` | `lagged` | `predicted` |

Explicit values are preserved. The package produced after replay specifies both options. When comparing a day's schedule with the package, `POST /api/v2/runs/{run_id}/study/match` removes the optional initial zero from requested times after validation. Every positive time remains significant.

## Identities

For each file, compute the SHA-256 digest of its exact UTF-8 bytes and express it in lowercase hexadecimal. Reserializing may change the fingerprint even when numbers remain equal. The manifest checks the relative integrity of the files without authenticating their author.

To combine two or three fingerprints, hash an ASCII line containing `gazflow-study/v1` followed by one line per fingerprint in the order below. End each line with a single LF, including the last line.

1. Scenario identity combines network and scenario, including explicit model and solver choices.
2. Calculation identity combines scenario identity, engine and schedule.
3. Publication identity combines calculation identity and publication metadata.

Reducing outputs alone therefore leaves the calculation identity unchanged. The five files contain no result trajectory. The publication fingerprint covers its metadata. Work packages A06 to A08 of the [plan](../../plans/plan-implementation-simone.md) cover storage, verification of exported result content, archive integrity and cold replay.

## Export and replay over HTTP

Each new transient run stores its result and package in the same SQLite transaction. Earlier results remain accessible after the first migration. If there is no package, the study download route returns 404. The legacy `/export` route provides results alone, which are insufficient for replay.

```sh
curl -fS "http://localhost:3001/api/v2/runs/$RUN_ID/study" -o etude.zip
curl -fS -H 'Content-Type: application/zip' --data-binary @etude.zip \
  http://localhost:3002/api/v2/studies/replay
```

The server reads six files at the root of a single-volume ZIP32 archive without writing the inputs to disk. The ZIP size and total uncompressed size are each limited to 64 MiB. Both uncompressed and Deflate entries are accepted. The server verifies fingerprints before calculation. The package contains the network and controls needed to run without access to the original catalog. Check network redistribution rights before sharing.

Replay uses the receiving server's engine, recomputes steps and creates distinct local IDs. It retains the UTC origin from the package. For a relative request, this conventional origin is set at publication and does not indicate a measurement date. The output schedule is prescribed and internal steps are recomputed. Compare results and engine identities before drawing conclusions about reproducibility.

The original replay network remains accessible by its `replay-network-…` ID after restarting with the same database. The server reads the package associated with this ID and checks the network fingerprint against the result. Reading leaves the network out of the catalog. An explicit edit creates an in-memory revision for the session. The original package remains unchanged. For deployments that isolate users, apply the same access policy to results, packages and their networks.

The profile, server features and dependency and executable fingerprints document the build. When building from a clean revision, set `GAZFLOW_BUILD_REVISION` to the full Git SHA at build time. CI supplies it automatically. If absent, `revision` is `null`. JSON parsing preserves floating-point values on round trips. This fix may change the fingerprints of scenarios read by earlier versions.
