# B12 · Run campaigns from the command line

Decision of 16 December 2026 following the [B11 acceptance test](../../testing/campaigns-b11.md). Use an API v2 campaign client and keep the Rust service available in-process without HTTP. Defer the standalone calculation executable.

## Verified need

Both campaigns run on a network-isolated machine without a browser. The two fixed-control GasLib-11 nominations require six steps each. The public ODRÉ demand profile requires 1,463 steps and publishes only 24 outputs. The local server manages the database, network versioning, idempotency keys, retries and blocks. All three results match the synchronous calls. Interrupting a process requires waiting for the lease and running through the steps again. A second calculation entry point would leave this cost unchanged.

The established workflow is to prepare files, start several calculations, close the terminal and retrieve the results later. A lightweight client can submit requests and read pages without opening the frontend. The `gazflow-study` service supports testing calculations directly in Rust, including search rejections without IPOPT. The server remains responsible for queue persistence. Study packages continue to move between installations via the API's ZIP workflow.

## When to reconsider

Reconsider the executable if a computing environment prohibits local sockets, a scheduler requires a single process without a service, or measurements show that HTTP overhead is prohibitive. In that case, compare identical inputs using the same engine and artifacts for successful runs, interruptions and searches without a witness. A cold-start measurement that includes binary fingerprinting cannot isolate network overhead.
