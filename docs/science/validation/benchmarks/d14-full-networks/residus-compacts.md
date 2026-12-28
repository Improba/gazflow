# B13 · Pipe residuals in Newton trial steps

For the [GasLib-135 reference case](reemploi.md), 6 673 assemblies of 3 533 cells
represent 23 575 709 local evaluations over 24 h. A line search evaluates
each cell residual to decide whether to accept the new state. It uses
neither the local gradient nor its positions in the sparse matrix.

## Data written and checks retained

The [cell calculation](../../../../../back/crates/gazflow-core/src/assembly/system/transient.rs) writes four numbers per valid cell to a contiguous
array, or 32 bytes of values before error encoding. These are the momentum
and continuity residuals and the two mass balance scales. Both endpoint
contributions to the nodal balance are read directly from the trial state
vector in the same cell order and orientation.

The eight derivatives and [spatial terms](reemploi.md) remain in a separate array.
A scalar trial avoids rewriting them. Before starting its calculations,
[network assembly](../../../../../back/crates/gazflow-core/src/assembly/system.rs) invalidates them for rank checking and the next
stage. Only a successful differentiated assembly across all cells can make
them available again. The current trial may still use the previous spatial
terms if the mesh, gas and four SI port values are identical. Each assembly
resets the global matrix to zero.

## Verification

The [reuse tests](../../../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs) compare a parallel run using reused arrays with a
sequential run using fresh arrays, bit for bit. They vary the historical
density and then each unknown by one representable increment. For these
states, both evaluation modes, with and without derivatives, must yield the
same residuals and balance scales. A trial with two failing cells checks
error order and removal of invalid data.

The two-CPU Docker check passed 125 tests across the library and the
`transient_box`, `transient_network`, `transient_restart` and
`transient_station` suites. Three tests disabled by default are excluded,
two estimator comparisons and a station convergence diagnostic.

Fewer local writes do not directly quantify simulation time savings.
The [D14 protocol](README.md) measures the full day with the same number of
steps, checks and outputs. The 2 s target applies to the complete integration.
