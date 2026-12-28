# B13. SIMD reference case of cell continuity.

In the [implicit assembly](../../../../../back/crates/gazflow-core/src/assembly/system/transient.rs), pipe cells share a continuity law. Before forming the residual, the general path selects the gas law, evaluates densities, applies historical corrections, and handles errors. It must also compute the momentum and, upon request, derivatives. The propagation across shared lines between cells involves ordered additions. Vectorizing the entire path would blur these operations, the state storage, and local computations.

The [independent reference case](../../../../../back/crates/gazflow-core/examples/b13_simd.rs) thus isolates the cell-independent parts of the [Euler residual](../../../../../back/crates/gazflow-core/src/transient/pipe.rs) for a history without correction. Columns contain half-volume divided by time step duration, current and past densities at both ends, followed by the two current oriented flows. For each cell, subtract the past density from the current density at each end. Add the two density variations and multiply by half-volume per second, then add outgoing flow minus incoming flow. No inter-cell grouping. No modification of the solver, thresholds, or error handling procedures.

## What is being verified

The synthetic test case comprises 3,533 frictionless horizontal cells of varying lengths and diameters, ideal gas at 300 K, with a 20 s time step. The number of cells matches the size of D14, with no GasLib data provided. Flows are positive, negative, or zero. The traversal orders are identical. Both programs must reproduce **bit by bit** the continuity residuals of the public `euler_box` function across the 3,533 cells. Sizes from 0 to 17 and neighborhoods of 64 and 128 also verify small batches, loop tails, and absence of writes outside the prefix. The fingerprint covers 64-bit binary numbers in little-endian order.

The safe Rust loop code is shared between the two executables. One compilation disables loop vectorization and SLP vectorization. The other retains standard LLVM settings. Dependencies remain identical. The [check](verify.py) isolates the `continuity_batch` body in the intermediate LLVM representation and the x86-64 assembler. It requires scalar subtractions, multiplications, and additions for the first branch, and vector operations in double precision for the second. It rejects contraction or reassociation indices. If the compiler fails to vectorize the loop, or if the target or symbol form does not allow this verification, no SIMD acceleration is assigned.

## Exploratory result on a single thread

The Rust 1.88.0 compiler with LLVM 20.1.5 produced both executables for Linux x86-64. All passes were pinned to logical processor 0. The median of each path is based on four alternating measurements after a warm-up pair. A pass repeats 2,000 times the batch of 3,533 cells already arranged in columns.

| Path | Arithmetic observed in the loop | Median time per cell |
|---|---|---:|
| Scalar | Scalar addition, subtraction, and multiplication | 0.976260 ns |
| Autovectorized | Two doubles per SIMD addition, subtraction, and multiplication | 0.624259 ns |

The median duration of **this isolated loop** decreases by 36.1%. Code LLVM and assembler inspection confirmed the expected loop forms. Each iteration reproduces the bit-by-bit residuals of the public `euler_box` function, including tests on incomplete batches. The ten iterations, including warm-up, produced the same SHA-256 fingerprint of the 3,533 results, `4120094b69a7097e592bdd42bfb67b99593179ed7a8e252a20f7a80ea62cb48d`.

The cost of column-wise storage is excluded from timing. Thus, the measurement demonstrates no gain on the full engine, on day D14, or on a parallel execution. The [synthesis](summary.json) preserves medians, observed pathways count, and program fingerprints from source, log, and results. Compilation files and raw logs remain outside the repository.

## Reproduction

In the Linux x86-64 development container after [CPU reservation](../d14-full-networks/README.md), since `/app/back`, provision a writable and executable parent directory for results. Rust dependencies must already be present. Maintain the same compilation settings, without any external approximate calculation options. The output directory must be new. Python tests perform no compilation or measurement.

```sh
D=../docs/science/validation/benchmarks/b13-simd
python3 -B -m unittest discover -s "$D"
sh "$D/run.sh" /results/continuity
python3 -B "$D/verify.py" /results/continuity
```

The [launcher](run.sh) preserves the Rust version, source fingerprint, both executables, and LLVM and assembler outputs. Sequential execution pins each child to the same authorized CPU. A warm-up pair precedes four alternating pairs. The log retains raw passes. The report provides median times in nanoseconds per cell, over 2,000 evaluations per batch per pass.

This time step excludes preparation of columns, evaluation of gas, identity checks, branching, writing of common lines, and the remainder of Newton's method. The work packages are reused in memory. This reference case does not measure the interest of converting the current data layout, nor the complete TR-BDF2 simulation, nor the gain achieved with multiple threads. Any future integration would require timing also the storage, preserving cell-wise errors, and re-running identity checks and alternate measurements across the full study.
