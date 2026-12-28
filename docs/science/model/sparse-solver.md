# Sparse linear solver from the core v2

`gazflow_core::linalg::SparseSolver` separates motif analysis, factorization of its coefficients, and solution of (Ax=b). `CscPattern` represents a square storage matrix in column-wise compressed sparse (CSC) format. Row indices are strictly increasing within each column. An entry may pass through zero while preserving its position in the motif.

`FaerSparseLu` uses the COLAMD column ordering followed by the LU sparse factorization from Faer 0.22.6 with partial row pivoting. The analysis can be reused with new coefficients as long as the indices remain the same. A change in the pattern requires a new analysis. Row pivoting is recalculated at each factorization. Factors from a given matrix can also be used for multiple right-hand sides. The implementation uses a thread for these operations.

A singularity detected in the structure, a numerical failure, and finite coefficients trigger distinct error messages. Faer 0.22.6 triggers a `panic` when it encounters an exact zero numerical pivot in its LU sparse factorization. The core intercepts this case using Rust's standard backsubstitution mode and discards local factors. The `panic = "abort"` mode does not allow this recovery.

## Benchmark Criterion

The benchmark assembles a binary tree with (m+1) nodes and (m) pipes, then fixes the root pressure by removing its incidence row. In the parent-child ordering, the reduced incidence matrix (B) is triangular with a unit diagonal. The saddle system

\[ A=\begin{pmatrix}0 & B\\ B^\mathsf{T} & -D\end{than} \]

is therefore full rank. (D) is diagonal and positive. In the homogeneous system, (Bq=0) implies (q=0), and (B^\mathsf{T}p=0) implies (p=0). The benchmark measures 10,000 and 100,000 unknowns and verifies the solution using a right-hand side computed from incidence and pipe equations based on an expected vector.

Assembly is performed before timing. The benchmark measures the COLAMD analysis, a new factorization using previously available analysis, and a solution using previously available factors. The last two measurements include the checks and allocations of their public calls.

From `back/`, within the `gazflow-noyau-ci:1.88` container and with cache dependencies, the following command reproduces the benchmark on logical CPU 1. Choose an available CPU on the measurement machine.

```sh
export CARGO_PROFILE_BENCH_LTO=false
export CARGO_PROFILE_BENCH_CODEGEN_UNITS=16
taskset -c 1 cargo bench --offline -p gazflow-core --bench sparse_saddle
```

The fill is the ratio between the number of stored positions in (L) and (U), counting the diagonal only once, and the number of stored positions in (A). The CSC volume of the factors includes both diagonals, the values, the row indices, and the column pointers. The benchmark also reports the working space size requested by faer. The excess capabilities of the allocator, permutations, and process memory are excluded from this volume.

## Initial measurement

Intel Core Ultra 7 155H, Linux x86-64, Rust 1.88.0, faer 0.22.6 and Criterion 0.5.1. The container is pinned to logical CPU core 1. Criterion uses 20 samples per operation, with 2 seconds of warm-up and a target measurement duration of 4 seconds. Each measurement provides the central estimate and the 95% confidence interval displayed by Criterion.

| Unknowns | COLAMD analysis | Factorization on reused analysis | Solution on reused factors |
| ---: | ---: | ---: | ---: |
| 10 000 | 1.619 ms [1.486 to 1.770] | 0.957 ms [0.906 to 1.007] | 0.0886 ms [0.0869 to 0.0905] |
| 100 000 | 17.202 ms [16.490 to 18.064] | 9.233 ms [8.926 to 9.529] | 1.130 ms [1.031 to 1.253] |

| Unknowns | Positions in A | Positions in L/U | Fill | CSC volume of the factors | Working space for factorization | Maximum absolute error on the solution |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 000 | 24 996 | 25 034 | 1.001520 | 720,560 bytes | 320,000 bytes | 2.398 × 10⁻¹⁴ |
| 100 000 | 249 996 | 250 048 | 1.000208 | 7,200,784 bytes | 3,200,000 bytes | 5.773 × 10⁻¹⁵ |

A separate execution of the Criterion binary with the `100000 --test` filter reached a peak RSS of 41,000 Kio (40.0 Mio). The measurement comes from `resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss` under Linux, after launching the binary via `subprocess.run`. It includes matrix construction and benchmark allocations.

Multiplying the number of unknowns by ten increases the number of positions in the factors by a factor of 9.99 for this family of trees. This result establishes a baseline for the kernel. The effects of cycles, transient meshing, and components will depend on their own matrices.
