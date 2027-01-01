# Verify GazFlow

[Documentation](../README.md) · [Development workflow](../architecture/overview.md#development-workflow) · [Prepare the data](#prepare-the-data) · [Backend and API](#backend-and-api) · [Performance](#scientific-validation-and-performance)

The tests run in Docker. The [automatic suite](../../scripts/ci.sh) also controls compression balances, inventory scheduling calendars, hydrate tests without archives, and the branched prototype. Tests requiring measurements or a local corpus are replayed according to each scientific document. The [scientific matrix](../science/validation/README.md) specifies the input data, independent reference, and tolerance for each case.

The command `./scripts/ci.sh` executes both configurations in sequence. On GitHub, the [workflow](../../.github/workflows/ci.yml) distributes them across two machines with the same corpus and a 60-minute limit each. To target a job, `./scripts/ci.sh --standard` executes scientific checks, Clippy, the standard Rust suite, C12 control, and the frontend. `./scripts/ci.sh --ipopt` executes the Rust suite with IPOPT, nominations, connector replays, and the HTTP contract. Both commands assume that the corpus is already prepared.

The concurrency group includes the branch and event type. A new push
supersedes earlier push checks on the same branch. The scheduled validation
and a push can run concurrently without cancelling each other.

To replay a specific task, start from the [usage deviations](../plans/ecarts-simone.md). The [acceptance test R12](observation-prevision-r12.md) follows a hidden pressure and a hourly forecast. The [acceptance test C10](transport-plan-c10.md) verifies that two plans provide the same service before comparing their costs.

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

CI also verifies the [scientific documentation consistency](../science/validation/coherence.md), Rust settings, and TransHyDE examples. External spreadsheet replays are separated.

The [Campaign #152](../science/validation/benchmarks/performances-22-decembre.md) documents the two revisions compared, the scope of twelve steady-state GasLib tests, and the rounding of the 54 medians from each revision, with the old protocol (one measurement per revision, 20% threshold per median).

To compare two revisions like CI, extract the database into a separate folder (for example, `git worktree add ../gazflow-base <commit>`), then launch from the root of the candidate revision.

```bash
./scripts/bench-ci.sh ab ../gazflow-base bench-results
python3 scripts/compare-bench.py bench-results/tete --base bench-results/base
```

The script first compiles the two revisions, then measures them in alternating cycles (A B, B A, A B, B A; `BENCH_ROUNDS`, 4 by default) within `bench-results/base/tour-N` and `bench-results/tete/tour-N`. Both revisions follow the candidate script's protocol: same benchmarks, two Rayon threads by default (`BENCH_THREADS`), Criterion with 1 s warm-up, 2 s measurement, and 50 samples (`BENCH_CRITERION_ARGS`). The script caps compilation jobs and Rayon threads for both revisions at the [host ceiling](cpu-budget.md) and any lower exported `GAZFLOW_MAX_THREADS`. It defers the standalone comparison when the Linux cgroup v2 budget is fractional and uses one thread on other systems. Run it separately from shared campaigns. `./scripts/bench-ci.sh bench-results` measures the current revision once. Compare two such directories with `compare-bench.py … --base …`.

The [Criterion Comparator](../../scripts/compare-bench.py) pairs cycles of the same number and computes, for each benchmark, the candidate/base ratio per cycle. A benchmark regresses if the median of these ratios exceeds 1.25, if at least three out of four cycles exceed 1.10, and if the median deviation exceeds 10 ns: a benchmark of a few nanoseconds, sensitive to processor frequency, does not decide alone. A global guard also fails if the geometric mean of the median ratios exceeds 1.10. A measured benchmark on only one side (added, renamed, or removed) and an absent base trigger a warning, not a failure. Thresholds are set via options (`--help`). The [Rule Tests](../../scripts/test_compare_bench.py) are launched with `python3 -B scripts/test_compare_bench.py`. These relative thresholds are independent of the duration objectives for a 24-hour transient simulation. The [Verification #135 Balance](../science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md) retains both passes and binary constant local checks.

CI checks the generated types from OpenAPI and then validates TypeScript files and Vue components with `vue-tsc`. It runs on every update to `main` and every pull request. The Criterion benchmark compares the pull request against its base, or the push to `main` at the commit preceding it. It is **blocking for pull requests**; on `main`, it publishes the same table in the task summary and a warning, without failing. If the base fails to compile with current benchmarks, or during manual launch, CI records only the head measurements. Four cycles fit within the 90-minute task limit: two release compilations totaling approximately 20 to 25 minutes, followed by eight 4- to 5-minute measurements; a fifth cycle would leave insufficient margin. The [0.2.x Kernel Archives](../archive/v1/README.en.md) preserve the protocol and prior results prior to the switch.

## Replay scenarios

[Restore the 62 transferred actions](reprise50/README.md) · [Check continuity across multiple networks](../science/validation/planning/newton50/README.md) · [Test another nomination](../science/validation/transient/c05/nomination50/README.md)

[Restore a GFS2 log](reprise49/README.md) · [Control nitrogen expansion from CLI](../science/validation/transient/e06/tube49/mesures/README.md) · [Measure the effect of delays on linepack](../science/validation/transient/regulation49/README.md)

[Identify a persistent balance discrepancy without indexing](surveillance47/README.md) · [Adjust hourly timing](prevoir47.md) · [Replay observed delay](prevoir47b.md) · [Cylinder in CLI and in the interface](../science/validation/transient/e06/cuve/etude/README.md)

[Detect a segment-wise balance interruption](surveillance46/README.md) · [Provide backup during a measurement outage](prevoir46.md)

[Interpret mass indices](surveillance45/README.md) · [Compare predictions in case of failure](prevoir45.md)

[Resume monitoring after an interruption](surveillance42/README.md) · [Test an hourly forecast on ODRÉ](prevoir42.md)

[Track estimation, prediction, losses, and minute-by-minute publication continuously](surveillance40.md) · [Replay the six projects](../plans/six-chantiers.md)

[Re-read three folders on a clean server](passation40/rejeu.md) · [Test alarms without pressure forecast](r14-inventaires.md) · [Monitor the 23 use cases](../plans/parite-donnees-publiques.md)
