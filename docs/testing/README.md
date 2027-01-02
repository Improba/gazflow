# Verify GazFlow

[Documentation](../README.md) · [Development workflow](../architecture/overview.md#development-workflow) · [Prepare the data](#prepare-the-data) · [Backend and API](#backend-and-api) · [Performance](#scientific-validation-and-performance)

The tests run in Docker. The [automatic suite](../../scripts/ci.sh) also controls compression balances, inventory scheduling calendars, hydrate tests without archives, and the branched prototype. Tests requiring measurements or a local corpus are replayed according to each scientific document. The [scientific matrix](../science/validation/README.md) specifies the input data, independent reference, and tolerance for each case.

For transient runs, use the [pressure summary checks](transient83.md)
to distinguish partial calculations from reduced output. The
[wave guide](../science/README.md#pressure-waves-in-gas-networks) separates
grid selection, sampling and propagation. Reproduce the [Newton transfer tests](../science/validation/transfer98.md) and [wave comparisons](../science/validation/acoustic99/README.md#repeat-locally)
locally. Compare discrepancies with the [engineering quantities at stake](../science/validation/impact98.md).

## Hosted budget and local suites

[GitHub Actions](../../.github/workflows/ci.yml) runs a single Linux job
with a **five-minute timeout** on a push to main, a pull request or a manual
dispatch. [The same command](../../scripts/ci-core.sh) checks the core Rust
library, documentation and offline references. It needs Python 3.11+ and
Docker. It downloads no network datasets. There is no scheduled job or
automatic desktop build. Superseded runs on the same ref and event cancel
automatically.

After [preparing the data](#prepare-the-data), select a local suite. Run
one at a time under the [CPU budget](cpu-budget.md). None is scheduled.

| Command from the repository root | Coverage |
|---|---|
| `./scripts/ci-core.sh` | Reproduce the short GitHub check |
| `./scripts/ci-local.sh full` | API contracts, complete standard and IPOPT Docker suites, frontend, GasLib-39, quick and scientific validation |
| `./scripts/ci-local.sh nightly` | Long validation, NoVa controls, three independent study replays, ODRÉ days and analytical checks |
| `./scripts/ci-local.sh native` | Native triangle on the current Linux host, one CPU, no emulation |
| `./scripts/bench-ci.sh bench-results` | Criterion on the local candidate |
| [Desktop build commands](../../deployment/README.md#building) | Explicit Linux and Windows packaging |

The [local launcher](../../scripts/ci-local.sh) writes long-run and native reports
to new directories in `bench-results/`. For a cross-platform comparison,
collect the two native reports at the same clean revision and run
`python3 -B scripts/native74/triangle.py "$(git rev-parse HEAD)" X64.json ARM64.json`.
The original [full CI](workflow-history/ci.yml), [native comparison](workflow-history/native74.yml)
and [desktop](workflow-history/desktop.yml) definitions are historical source
records outside the active workflow directory.

To run just one subset, use `./scripts/ci.sh --standard` for Clippy, standard
Rust tests, C12 and the frontend, or `./scripts/ci.sh --ipopt` for native
solver tests, nominations, connector replays and HTTP contracts.

To replay a specific task, start from the [usage deviations](../plans/ecarts-simone.md). The [acceptance test R12](observation-prevision-r12.md) follows a hidden pressure and a hourly forecast. The [acceptance test C10](transport-plan-c10.md) verifies that two plans provide the same service before comparing their costs.

## Transient regression tests

The [regression guide](regression77.md) distinguishes historical observations
from executable error limits. The [local campaign](../plans/consolidation-76-81.md)
links the generated networks, rapid manoeuvres and memory tests. Keep the
long replays and paired measurements off the hosted runner.

## Check the form and local calculation

The [three examples](../quickstart.md#run-calculations-from-the-command-line) use GasLib-11. The `cargo test --locked -p gazflow-server --features nlp-ipopt --test stationary_service --test offline_transient` suite within the `back` container verifies, in particular, that a nomination replay matches the HTTP archive after normalizing execution identifier values.

On a local disposable server without authentication using IPOPT, GasLib-11, the frontend connected to this API, and Chromium installed for Playwright, execute `node scripts/test-calculation-browser.cjs DOSSIER_NEUF` from the root. Create the directory beforehand. `GAZFLOW_FRONT_URL` designates the local address on `127.0.0.1`, and `PLAYWRIGHT_MODULE` specifies the Playwright path. The test writes inputs, responses, CSV files, and screenshots. It checks six points, demand changes, absence of implicit commands, form stability, and input consistency with HTTP requests. Two counterexamples also verify the presence of raw diagnostics behind the French explanation. From `back/`, with the engine installed and `DOSSIER` designating the absolute path to the measurements folder, execute the seven studies, including the transient pressure dip and the GERG table variant.

```bash
for nom in jour pointe steady not_found infeasible transient table; do
  code=0
  gazflow-back run "$DOSSIER/$nom.json" > "$DOSSIER/$nom.cli.json" || code=$?
  case "$nom" in
    not_found) attendu=3 ;;
    infeasible) attendu=4 ;;
    *) attendu=0 ;;
  esac
  test "$code" = "$attendu" || exit 1
done
```

Return to the repository root. Launch `node scripts/test-calculation-browser.cjs DOSSIER_NEUF --compare` to compare each result against its HTTP response, excluding `run_id` and `outcome.replay_run_id`.

Then launch `node scripts/test-calculation-browser.cjs DOSSIER_NEUF --reopen`. The transient local re-read verifies the complete result and displays the first overshoot. The `node scripts/test-b10-browser.cjs` acceptance test adds a pressure recovery within limits of 400 s. It checks navigation to an unpublished time instance and the linepack dip. To save the capture, define `GAZFLOW_UX_CAPTURES` to an existing directory.

## Prepare the data

```bash
./scripts/fetch-import-corpus.sh
./scripts/fetch_test_corpus.sh
./scripts/verify_test_corpus.sh
```

The corpus download retries up to three times for transient errors. If a mandatory source remains unavailable, the command fails before replacing existing files. A [local HTTP test](../../scripts/test_fetch_test_corpus.py) simulates a 504 response followed by success, then a 404 response. Semantic and fingerprint checks remain necessary.

The [operational corpus](corpus/README.md) aggregates versioned synthetic cases and externally verified datasets checked by fingerprint. The GasLib data downloaded into `back/dat/` remains local. Compose mounts `docs` into both containers. Direct backend tests default to one Cargo build job, one test thread, one Rayon thread and one thread per native library. The interactive development server sizes its own Rayon pool under the [engine limit](../../deployment/README.md#thread-count).

## Backend and API

```bash
docker compose build back
docker compose run --rm --no-deps back cargo test --workspace --locked
docker compose run --rm --no-deps back cargo test --workspace --locked \
  --features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt
docker compose run --rm --no-deps back cargo clippy --workspace --locked \
  --features gazflow-server/nlp-ipopt,gazflow-io/nlp-ipopt -- -D warnings
```

On a shared Linux host with cgroup v2, use the [CPU quota launcher](cpu-budget.md) after building the image. For example, `python3 -B scripts/cpu/budget.py -- cargo test --workspace --locked` shares a host budget with a second launcher command. Direct Compose commands, image builds and CI runs are separate. Schedule them within the same machine budget.

To isolate the production contract, target `cargo test -p gazflow-server --test api_v2` within the same container. The `nlp-ipopt` suite covers NoVa, capacity, and N-1. The suite without this feature also verifies the diagnosis of unavailable functionality.

## Scientific validation and performance

```bash
./scripts/validation.sh rapide
./scripts/validation.sh validation
./scripts/validation.sh nocturne
./scripts/bench-ci.sh bench-results
```

The quick profile covers the kernel. The validation profile compares results against matrix oracles. The night profile runs transient tests in release and the solver's empty benchmark. Performance comparisons must preserve the same case, physical closure, and measurement conditions. [Benchmark conventions](../science/model/07-numerics.md)

## Frontend and full control

```bash
./scripts/front-test.sh
docker compose run --rm --no-deps front npm run typecheck
./scripts/ci.sh
```

The local suite also verifies the [scientific documentation consistency](../science/validation/coherence.md), Rust settings, and TransHyDE examples. External spreadsheet replays are separated.

The [Campaign #152](../science/validation/benchmarks/performances-22-decembre.md) documents the two revisions compared, the scope of twelve steady-state GasLib tests, and the rounding of the 54 medians from each revision, with the old protocol (one measurement per revision, 20% threshold per median).

To compare two revisions locally, check out the base revision into a separate folder (for example, `git worktree add ../gazflow-base <commit>`), then launch from the root of the candidate revision.

```bash
./scripts/bench-ci.sh ab ../gazflow-base bench-results
python3 scripts/compare-bench.py bench-results/tete --base bench-results/base
```

The script first compiles the two revisions, then measures them in alternating cycles (A B, B A, A B, B A; `BENCH_ROUNDS`, 4 by default) within `bench-results/base/tour-N` and `bench-results/tete/tour-N`. Both revisions follow the candidate script's protocol: same benchmarks, two Rayon threads by default (`BENCH_THREADS`), Criterion with 1 s warm-up, 2 s measurement, and 50 samples (`BENCH_CRITERION_ARGS`). The script caps compilation jobs and Rayon threads for both revisions at the [host ceiling](cpu-budget.md) and any lower exported `GAZFLOW_MAX_THREADS`. It defers the standalone comparison when the Linux cgroup v2 budget is fractional and uses one thread on other systems. Run it separately from shared campaigns. `./scripts/bench-ci.sh bench-results` measures the current revision once. Compare two such directories with `compare-bench.py … --base …`.

The [Criterion Comparator](../../scripts/compare-bench.py) pairs cycles of the same number and computes, for each benchmark, the candidate/base ratio per cycle. A benchmark regresses if the median of these ratios exceeds 1.25, if at least three out of four cycles exceed 1.10, and if the median deviation exceeds 10 ns: a benchmark of a few nanoseconds, sensitive to processor frequency, does not decide alone. A global guard also fails if the geometric mean of the median ratios exceeds 1.10. A measured benchmark on only one side (added, renamed, or removed) and an absent base trigger a warning, not a failure. Thresholds are set via options (`--help`). The [Rule Tests](../../scripts/test_compare_bench.py) are launched with `python3 -B scripts/test_compare_bench.py`. These relative thresholds are independent of the duration objectives for a 24-hour transient simulation. The [Verification #135 Balance](../science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md) retains both passes and binary constant local checks.

The standard local suite checks generated OpenAPI types and then validates
TypeScript and Vue components with `vue-tsc`. Performance comparisons are
explicit local checks. The [kernel archives](../archive/v1/README.en.md)
preserve earlier measurements.

## Replay scenarios

[Restore the 62 transferred actions](reprise50/README.md) · [Check continuity across multiple networks](../science/validation/planning/newton50/README.md) · [Test another nomination](../science/validation/transient/c05/nomination50/README.md)

[Restore a GFS2 log](reprise49/README.md) · [Control nitrogen expansion from CLI](../science/validation/transient/e06/tube49/mesures/README.md) · [Measure the effect of delays on linepack](../science/validation/transient/regulation49/README.md)

[Identify a persistent balance discrepancy without indexing](surveillance47/README.md) · [Adjust hourly timing](prevoir47.md) · [Replay observed delay](prevoir47b.md) · [Cylinder in CLI and in the interface](../science/validation/transient/e06/cuve/etude/README.md)

[Detect a segment-wise balance interruption](surveillance46/README.md) · [Provide backup during a measurement outage](prevoir46.md)

[Interpret mass indices](surveillance45/README.md) · [Compare predictions in case of failure](prevoir45.md)

[Resume monitoring after an interruption](surveillance42/README.md) · [Test an hourly forecast on ODRÉ](prevoir42.md)

[Track estimation, prediction, losses, and minute-by-minute publication continuously](surveillance40.md) · [Replay the six projects](../plans/six-chantiers.md)

[Re-read three folders on a clean server](passation40/rejeu.md) · [Test alarms without pressure forecast](r14-inventaires.md) · [Monitor the 23 use cases](../plans/parite-donnees-publiques.md)
