# Ordered traversal of transport columns

The [mixing benchmark](../lu42/README.md) provides the case, the two parcel distributions, the timer, and the output comparison. Both versions already use LU reutilization. Only the file [`transport.rs`](../../../../../../back/crates/gazflow-core/src/quality/transport.rs) differs between measurements.

## Verification of order

The four transport inputs call `advance_with_sources`. Before each advance, `validate_storage` checks that the column keys exactly match the storage pipe keys in the topology. `FluxPlan::new` traverses the same ordered table and retains all pipes, even those with zero flow. Direct transfers remain separate. During front movements and thermal relaxation, only the column values change.

The calculation of the next front, node mixing, and parcel displacement therefore traverse the columns and flows in the same order. For each of these three operations, access to the columns reduces from O(P log P) to O(P) per front across P pipes. This estimate excludes the mixing resolution, parcel operations, and optional thermal and source treatments. The order of additions, checks, and thresholds remains unchanged.

The [transport test](../../../../../../back/crates/gazflow-core/tests/transient_transport.rs) `ordered_columns_keep_idle_pipes_and_skip_direct_links_across_fronts` checks hydrogen flow through two pipes, the second of which is oriented against the flow. It inserts an inactive pipe and a direct link, then verifies the rejection of a restart that preserves the number of columns but replaces an identifier.

## Measurement

Re-run the [setup and measurement script](../lu42/reproduction.md) within a container limited to two CPU cores. Launch under `/ref` the previous version without ordered traversal, under `/app` the version with ordered traversal, and under `/work` a new results directory. Replace the verification of the old benchmark's sources with the following commands, without altering the rest of the protocol.

```sh
q=back/crates/gazflow-core/src/quality
sha256sum -c <<'END'
76d00b4c629fad1333f5c14ad790766b7cf4c549763a4025f6e9e89e46228103  /ref/back/crates/gazflow-core/src/quality/transport.rs
39d2cde93fd760cc52f42fb138adff1dc14936b31ae3a93ed1e37bf64c00b897  /ref/back/crates/gazflow-core/src/quality/mixing.rs
298639b7e0f54e13e76473961d53f29529a780a4c1ae58118a62138d55b2c839  /app/back/crates/gazflow-core/src/quality/transport.rs
END
cmp "/app/$q/mixing.rs" "/ref/$q/mixing.rs"
```

The benchmark script writes `/work/rapport.json`. The [reader](comparer.py) checks the fingerprints of the data and results from both cases against the archive. It verifies medians and distinguishes pairs according to the order of the two passes.

```sh
python3 -B /app/docs/science/validation/transient/c05/colonnes45/comparer.py /work/rapport.json
```

Duration reduction compares the two medians. The paired reduction is the median of ten values `100 × (1 − candidat / référence)`. A negative value indicates a slowdown. The benchmark covers 150 s at fixed flows. The [driven day](../pilotage42/README.md#inventory-published) provides a separate check of complete outputs with compensated summation.
