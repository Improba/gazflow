# R08 · Mixing loop with single feed

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

The [pressure grid 1590](../nomination50/pression.json) previously rejected six mixture steady-state cases at equal demand. The [probe](sonde.patch) examines two of these rejections and one convergent reference case. The [replay](resultats.json) concerns the 16 settings of this nomination. Daily calculation and setpoint selection remain documented [with the nomination](../nomination50/README.md).

## Why does a zero-named output appear?

A zero withdrawal in `sink_666` does not prevent node ports from transporting flow. In the three most recent mixing loops probed, a strongly connected loop contains this node. No local injection, only one inflow from `sink_668` to `innode_2030`, at 1.5354 × 10⁻²⁸ kg/s. Its presence mathematically fixes the loop composition, even though its magnitude is below hydraulic balance precision. **One cannot therefore infer either a reliable flow direction on the ground or a measured composition.**

The [replay](diagnostic.py) checks connectivity in both directions and solves two systems for a unit concentration upstream. The first exactly adds the binary flow rates at ports. The second uses the coefficients already divided and rounded by the engine, then treats them as exact rationals. The difference measures the pressure drop at the junction, prior to potential factorization errors. In the [records](diagnostic.json), each node provides its identifier, incoming and outgoing flows, and local molar input. Each arc provides origin, destination, received flow, total incoming flow, and their ratio.

| Source variation by 11 (Pa) | Mix call | Nodes | Response to raw flows | Response to rounded coefficients in `sink_666` | Historical calculation |
|---:|---:|---:|---:|---:|---|
| −20 000 | 3 | 7 | 1 | −0.0004759 | Invalid concentration |
| −22 500 | 6 | 10 | 1 | −10.8754 | Factorization failure |
| −45 000 | 25 | 10 | 1 | 0.5349 | Convergence |

At −20 000 Pa, the input fraction of 2.573 × 10⁻¹⁰ is still multiplied by 4.950 × 10⁻¹¹ at the next junction. At −22 500 Pa, the ratio between return flow and input flow is exactly 1 after rounding, even though the external fraction is positive (6.791 × 10⁻¹⁷). The value 0.5349 of the convergent reference case refers to a concentration response before normalization. A common factor among constituents cancels out during conversion to molar fractions. It is therefore not an error of 46.51% in the published composition.

## Correction domain

In the [steady-state mixture](../../../../../../back/crates/gazflow-core/src/quality/mixing.rs), after a failure of the mixing system or invalid concentrations, an iterative Kosaraju traversal searches for strongly connected components with at least two nodes reachable from an injection. Each substituted block receives all its external inputs from a single upstream node that is reachable, with no local source. The sums of received flows must be finite and recover the denominators. The graph work is linear in the number of nodes and transfers. It is not triggered upon success.

For a constituent, the concentration at each node is a weighted average of those at its predecessors. If the maximum in a block exceeds the inlet concentration, all predecessors of that maximum must reach the same value. Tracing back along the arcs to the inlet leads to a contradiction. The same reasoning applies to the minimum. Therefore, the equality conditions at the upstream concentration uniquely determine the block solution for each constituent. The second attempt records these equalities in the matrix while preserving all physical flow rates for the balances.

No threshold cuts a small flow. Without a traceable inlet, with multiple parents or a local source, the block retains its initial equations. A failed second attempt reports both errors. There is neither a third attempt nor any modification to the transient transport. The factorization library may write its pivot error to the error output before the engine intercepts it. A previously accepted calculation may also suffer from rounding without triggering a correction.

## Grid verification

The [comparator](comparer.py) checks that the recorded input directories (including model and numerical parameters) are identical. It preserves rejection patterns and compares the fingerprints of the ten objects `result` already obtained against previous outputs. The fingerprint is based on the compact JSON encoding with sorted keys of the full object, excluding the computation time. The [pressure check](../nomination50/pression.py) re-reads the nominations, services, stations, and terminals, independently of the engine.

* Resolution succeeds for the 16 settings. The maximum deviation from the service is 6.651 × 10⁻¹¹ kg/s. The ten previous results remain unchanged.
* From −15,000 to −50,000 Pa, the 15 departures satisfy the study limits. This includes the five previously rejected departures at −20,000, −22,500, −37,500, −40,000, and −50,000 Pa. Each retains 39 original violations.
* At −100,000 Pa, the numerical rejection reveals **six pressures below the minimum**. Output 309 is at 4,973,212 Pa versus the required 5,001,325 Pa. There are 45 original violations. This departure remains rejected. None of the 16 departures respects the published network.

This steady-state check does not validate 24 hours of operation. The three points of nomination 0685 are re-read for historical audit purposes and are excluded from the comparison.

## Reproduction

In the Docker environment of [nomination50](../nomination50/README.md), two shared cores, without affinity, prepare three distinct copies of the binary `echelle40`. Compile within each copy from the directory `back` using `cargo build --offline --locked --release -p gazflow-io --example echelle40`. Maintain a separate target per copy or force recompilation of the kernel.

1. For the reference case, return only `back/crates/gazflow-core/src/quality/mixing.rs` to revision `4183e1a` (SHA-256 `39d2cde93fd760cc52f42fb138adff1dc14936b31ae3a93ed1e37bf64c00b897`). Obtain the directory `/old` via [rejouer.sh of nomination50](../nomination50/rejouer.sh) using this reference case. Preserve the input, initial guess, and output grid.
2. Apply [sonde.patch](sonde.patch) to the reference case using `patch -p1` from the root of its copy. Verify the SHA-256 of the instrumented file (`608a4e7eea15e59ccd81ebf9a7bbd9b611269a5cad37f7a5d8c41e613065409d`). Store the instrumented binary under `/binaires/sonde`.
3. Compile the corrected engine without sonde under `/binaires/apres`. The final rejeu SHA-256 of `mixing.rs` is `7834559a8fb5d0df40f3cb74896f40b4523d564febb0e19d76df124ebed8d23e` and that of `echelle40.rs` is `4005517d1132f1b9c4dfcc018293cbe80e78e636030f217036f39dd5b41fbb6e`.

From `/app/back`, using GasLib data and nominations 2476, 1590, and 0685 under `dat`, run in an empty output directory `/new`.

```sh
d=/app/docs/science/validation/transient/c05/melange50
bash "$d/rejouer.sh" /old /new /binaires/sonde /binaires/apres
python3 -B -m unittest discover -s "$d" -v
cargo test --locked --offline -p gazflow-core --lib quality::mixing
```

The last two commands do not require the GasLib archive.
