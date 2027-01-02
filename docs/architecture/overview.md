# GazFlow architecture

[Documentation](../README.md) · [API v2](api-v2.md) · [OpenAPI](../contracts/openapi-v2.yaml) · [Tests](../testing/README.md)

## Simulation workflow

The Vue/Quasar UI sends a typed request under `/api/v2`. The Axum server validates inputs, reserves a computation slot and runs the core in `spawn_blocking`. HTTP provides the final result and archives. The transient WebSocket stream publishes accepted steps and the terminal state. Archived data retain their version stamp and units. See the [API v2 contract](api-v2.md).

The [transient controller](transient76.md) separates trial states,
event handling, accepted samples and checkpoints. Only accepted endpoints
reach the diagnostic observers. The [implicit stage](stage84.md) checks
the step against both the starting guess and the converged solution.

## Rust workspace

| Crate | Responsibility | Internal dependencies |
|---|---|---|
| `gazflow-core` | SI quantities, physical models, options, stamps, solvers and balance checks | No other GazFlow crates |
| `gazflow-io` | GasLib, map and CSV table imports ([format](import-tables.md)), explicit conversions and network documents. Binaries include `cartography-import`, `tables-import` (import report) and `gaslib-to-tables` (GasLib export to tables). The API also imports all three formats | `gazflow-core` |
| `gazflow-study` | Study preparation and execution for transient simulations, nominations, planning, cost, state estimation and isolated studies. Provides the `gazflow-pipe` binary | `gazflow-core`, `gazflow-io` |
| `gazflow-server` | `gazflow-back` binary, API v2, WebSocket streaming and SQLite study persistence | `gazflow-core`, `gazflow-io`, `gazflow-study` |

The core receives parameters and study data through its Rust API. Adapters
handle files, HTTP and process settings. Stamped study results identify the
network and boundary conditions separately, along with the equation of
state, options and model references. See [conventions](../science/model/00-conventions.md).

Two verification tools are available directly in Rust. The
[characteristic calculation](../science/validation/acoustic99/README.md#use-and-limits)
returns samples directly to an observer. The optional [Newton direction check](../science/model/verify98.md#optional-rule) is a stepper policy.
Record its selection separately for replay. Neither is a public API v2
integrator option.

## Development workflow

Start with the [local installation](../../README.md#installation-and-verification). Run Cargo and npm inside Docker. For a targeted change, choose the relevant [test procedure](../testing/README.md). For full verification, run the commands below from the repository root. The first two download the test data.

The server image installs IPOPT and enables `nlp-ipopt` for NoVa, capacity and N-1.

```bash
./scripts/fetch-import-corpus.sh
./scripts/fetch_test_corpus.sh
./scripts/ci.sh
./scripts/validation.sh validation
```

Review the [numerical method](../science/model/07-numerics.md) and [performance reports](../performance.md) when a change affects runtime or solver accuracy.

### Cursor Cloud

In a VM configured for Docker-in-Docker, check `docker info` first.
If the snapshot provides Docker but the daemon is stopped, start it
with `sudo dockerd > /tmp/dockerd.log 2>&1 &` and wait for `docker info`
to succeed. Use `sudo docker` if the current session lacks Docker group
access. Follow the [local installation](../../README.md#local-web-application)
for data and services. With elevated access, the equivalent startup
command is `sudo docker compose up --build` from the repository root.

## Checks

[Compose](../../docker-compose.yml) mounts the backend at `/app/back`
and unversioned data at `/app/back/dat`. Keep both documentation mounts.
Rust embeds fixtures from `/app/docs` and the frontend generates API
types from `/docs/contracts/openapi-v2.yaml`. Keep the single-threaded
native library settings for reproducible IPOPT tests.

The [backend](../../docker/Dockerfile.back) uses `cargo watch` for source
changes. Rebuild the image with `docker compose build back` after changing
its system packages. The [frontend](../../docker/Dockerfile.front) runs
`npm install` on startup and caches dependencies in a named volume.
Use `docker compose config --volumes` to identify the project volumes
before troubleshooting a stale cache.

The [five-minute GitHub check](../testing/README.md#hosted-budget-and-local-suites)
covers core compilation and offline references. Run complete crate tests
with and without IPOPT, Clippy, frontend builds, scientific validation and
[performance comparisons](../testing/README.md#scientific-validation-and-performance)
locally.

The [architecture decisions](adr/) connect scientific requirements to code boundaries. The [work package table](../plans/plan-noyau-v2-lots.md) tracks progress.

## Desktop application

The Tauri shell in `desktop/` has its own Cargo workspace and toolchain.
It starts `gazflow-back` on the loopback interface and displays the same UI.
Keep Tauri dependencies out of `back/`. Study archives use `back/Cargo.lock`
to identify the engine dependencies. Shared pages use `isDesktop` through
the [desktop service](../../front/src/services/desktop.ts).
See the [desktop guide](../../deployment/README.md#desktop-application)
for builds and local data.
