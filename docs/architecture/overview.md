# GazFlow architecture

## Simulation workflow

The Vue/Quasar UI sends a typed request under `/api/v2`. The Axum server validates inputs, reserves a computation slot and runs the core in `spawn_blocking`. HTTP provides the final result and archives. The transient WebSocket stream publishes accepted steps and the terminal state. Archived data retain their version stamp and units. See the [API v2 contract](api-v2.md).

## Rust workspace

| Crate | Responsibility | Internal dependencies |
|---|---|---|
| `gazflow-core` | SI quantities, physical models, options, stamps, solvers and balance checks | No other GazFlow crates |
| `gazflow-io` | GasLib, map and CSV table imports ([format](import-tables.md)), explicit conversions and network documents. Binaries include `cartography-import`, `tables-import` (import report) and `gaslib-to-tables` (GasLib export to tables). The API also imports all three formats | `gazflow-core` |
| `gazflow-study` | Study preparation and execution for transient simulations, nominations, planning, cost, state estimation and isolated studies. Provides the `gazflow-pipe` binary | `gazflow-core`, `gazflow-io` |
| `gazflow-server` | `gazflow-back` binary, API v2, WebSocket streaming and SQLite study persistence | `gazflow-core`, `gazflow-io`, `gazflow-study` |

The core receives all parameters and study data through its Rust API. Adapters handle file access, HTTP networking and process settings. Each result includes separate fingerprints for the network and boundary conditions, together with the EOS, options and model references. [Conventions](../science/model/00-conventions.md)

## Checks

The workspace manifest is in `back/Cargo.toml`. Docker mounts the workspace at `/app/back`, unversioned data at `/app/back/dat` and documentation at `/app/docs`. The `scripts/verify_test_corpus.sh` script checks external test datasets. The frontend has a separate mount and its own Vitest tests.

CI runs tests for all crates with and without IPOPT, Clippy, frontend tests and the frontend build. The validation target covers available scientific cases. The performance target measures the base and proposed changes in four alternating rounds on the same runner. It blocks a pull request if a benchmark's median ratio exceeds 1.25 with at least three out of four rounds above 1.10, or if the geometric mean of ratios exceeds 1.10. On `main` it reports without blocking. A benchmark measured on only one side produces a warning. [Rule and reproduction instructions](../testing/README.md#scientific-validation-and-performance)

The [architecture decisions](adr/) connect scientific requirements to code boundaries. The [work package table](../plans/plan-noyau-v2-lots.md) tracks progress.

## Desktop application

The `desktop/` directory contains the Tauri window and its own Cargo workspace. It starts the `gazflow-back` binary on the loopback interface and displays the same UI. Tauri code stays outside `back/`. [Build and local data](../../deployment/README.md#desktop-application)
