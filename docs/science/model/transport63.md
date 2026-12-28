# Fixed-flow transport, work packages 63 and 65

## Scope and invariants

[Direct mixing](transport58.md) applies when components without storage, oriented
by the flows in the current phase, form an acyclic graph and the
injections guarantee heterogeneity. The eligibility conditions from
work package 58 remain in force. Delivery auditing and parcels carrying
enthalpy retain their original execution path. Hydraulic storage with
thermal relaxation can use direct mixing if composition transport
does not carry enthalpy.

During a fixed-flow phase, the [indexed sweep](../../../back/crates/gazflow-core/src/quality/transport/sweep.rs) associates each column
with its flow rate and local merge rule once. The first front time is
the minimum of the times needed to empty the exposed parcels. For
subsequent fronts, each column recalculates this time immediately after
withdrawals and inflows at both ends. At that point, the columns read
only the nodal compositions already calculated. The minimum can therefore
be determined during this traversal. All modes share the compensated
clock and final sampling of mixtures.

[Nodal mixing](../../../back/crates/gazflow-core/src/quality/transport/forward.rs) preserves the fractions received through a single inlet.
Both terms in each constituent’s balance are exactly the same product
of mass flow and concentration. A finite product yields a zero residual.
A nonfinite product triggers the full diagnostic. A direct link supplied
by a single node reuses that node’s effective concentrations on the same
basis. Junctions retain the calculation and checks for each constituent
from work package 58. An inflow with identical fractions directly
increments the parcel mass, with the same overflow check and without
changing the signs of zeros.

A complete withdrawal or a merge that changes the exposed composition
invalidates the outlet nodes. Each block reuses its list of modified pipes.
Once both blocks finish, mixing propagates the invalidations in the
original topological order. External exchanges, fuel, hydraulic residuals
and inventories retain the original summation order. If several pipes
fail simultaneously, the reported error comes from the first pipe in
identifier order. The calculation discards the working copy and leaves
the starting state intact.

## Execution options

In Rust, the `TransportState::set_execution` method takes the application’s
`TransportExecution` selection. The core reads no environment variables.
Copies of the state retain the selection and share the same worker pool.
The restart format omits this setting. On construction and after
deserialization, the core uses `Reference` until the application makes
another selection.

The [campaign launcher](../validation/transient/c05/calcul66/calcul.patch) reads the optional `GAZFLOW_TRANSPORT`
variable to compare modes using the same executable.

| Launcher value | Rust variant | Traversal for eligible phases |
| --- | --- | --- |
| `reference` | `Reference` | Historical traversal of columns, fronts and mixing. |
| `serial` or variable unset | `Serial` | Sequential indexed sweep. |
| `parallel` | `Parallel(Arc<rayon::ThreadPool>)` | Two contiguous blocks for 512 or more pipes if the budget permits. Otherwise, a sequential indexed sweep. |

All three modes check identifiers before traversing the two ordered tables
of elements and flows together. After acceptance, they write the new
compositions to their existing keys.

The scheduling threshold of 512 has no physical significance. The core
creates no worker pool. It requires an explicit pool of two workers for
this partition. Calls from a Rayon worker remain sequential. The
campaign launcher reserves a dedicated transport pool if `RAYON_NUM_THREADS=2`
and the budget permits. Hydraulic assembly and transport run in sequence.
The computation limit checked by the launcher is
$\min(4, \lfloor C/2 \rfloor)$, where $C$ is the capacity available to
the process or the host capacity `GAZFLOW_CPU_HOST_CAPACITY` if the
declaration includes a container quota `GAZFLOW_CPU_QUOTA`. A declared
quota above the limit prevents partitioning. The visible capacity,
any quota and `GAZFLOW_MAX_THREADS` must each allow two workers per
simulation slot. The number of slots is `GAZFLOW_MAX_CONCURRENT_SIMULATIONS`
or one by default for a standalone command. The [CPU launcher](../../testing/cpu-budget.md)
manages sharing between commands and the container’s CPU time limit.
With the `d14-timings` feature, the `transport_serial` and
`transport_two_blocks` counters identify the indexed path actually taken.

## Regression checks

The [tests](../../../back/crates/gazflow-core/src/quality/transport/sweep_tests.rs) compare serialized states and balances after each phase,
with restarts between phases and two flow reversals. The reference case
includes two injections feeding a junction, a direct link, two exits,
a pipe draining at both ends, another fed at both ends and a pipe at
rest. Two pipes have refined classes. Separate tests impose insufficient
capacity on several pipes and numerical overflow in mass or molar flow.
The partitioning test forces two blocks on seven pipes and uses a single
worker if the process has access to only one CPU. Another test checks
the fallback for a pool of the wrong size, a nested call and a pipe
count below the threshold of 512.

Comparison with the historical algorithm checks numerical identity.
It provides neither field measurements nor an estimate of discretization
error.

## Why these operations were selected

The [instrumented profile](../validation/transient/c05/calcul66/profil.patch) of revision `3c6fa3e8` covers the
86 400 simulated seconds of nomination 1590 with thermal relaxation,
a maximum step of 75 s and the [combined control](../validation/transient/c05/pilotage60/README.md#cross-check-without-new-correction).
The trajectory fingerprint for the 1 179 accepted steps matches that of
work package 60. The simulation takes 1 876.811 s on the shared machine.
The 5 920 calls to advance transport account for 1 305.844 s, or 69.6%
of the total. They include 702 479 subintervals with fixed fronts.

| Operation | Cumulative time (s) | Share of transport advance time |
| --- | ---: | ---: |
| Parcel movement and merging | 604.285 | 46.3% |
| Mixing | 483.157 | 37.0% |
| Finding the next front | 52.266 | 4.0% |
| Exchanges and hydraulic residuals | 46.987 | 3.6% |
| Inventories | 13.332 | 1.0% |
| Copying columns | 9.281 | 0.7% |

Other operations, including plan preparation, are not broken down.
The `forward` scope is included in `mix`. The hydraulic driver’s
`transport` scope covers only some calls to `advance`.
The 216.743 s spent on Newton solves include 106.844 s for assembly
and 48.628 s for factorization. These timings explain the priority
given to movement and mixing. To measure the gain, the [campaign check](../validation/transient/c05/calcul66/performance.py)
compares runs over the entire day after verifying the trajectories.

## First comparison on the shared machine

For every variant, the [daily report](../validation/transient/c05/calcul66/performance.json) reproduces the fingerprint from
work package 60, its 1 179 steps, a maximum balance residual of
1.114 × 10⁻⁸ kg and a final linepack change of −0.0418 kg.
No run meets the 300 s target.

| Order and mode | Simulation (s) | Newton (s) | `transport` scope (s) | Peak resident memory (KiB) |
| --- | ---: | ---: | ---: | ---: |
| 1. Sequential indexed | 1 564.741 | 203.571 | 533.990 | 504 752 |
| 2. Two-block indexed | 1 766.162 | 206.427 | 613.172 | 505 172 |
| 3. Reference | 1 272.662 | 144.932 | 465.271 | 504 684 |

All three variants used the same executable. The indexed sweep counters
record 5 920 calls for each variant, totaling 913.875 s in sequential
mode and 1 037.423 s with two blocks. Total runtime increases by 12.9%
between these two runs. Partitioning remains optional.

Sequential indexing takes 23.0% longer than the reference across
these two runs. However, the 2 374 Newton solves outside the modified
path also take 40.5% longer. Execution conditions were therefore
not comparable. A repeat in alternating order on the same processor
is needed to determine whether indexing reduces runtime for this case.
The detailed profile above uses a different instrumented binary and
does not serve as a speed reference.

## Alternating-order comparison and default selection

Using only CPU 3, one Rayon thread and the same executable, the
[four runs](../validation/transient/c05/calcul66/abba.json) reproduce the 1 179 steps of the historical day.
Runtimes for reference, indexed, indexed and reference execution are
1 156.60, 1 178.10, 828.05 and 930.72 s, respectively. Indexed execution
takes 1.86% longer in the first pair and 11.03% less time in the second.
Mean runtimes are 1 043.66 and 1 003.08 s. The two indexed runs alone
differ by nearly 30%. The gain is not reproducible across both pairs.
The core therefore retains the historical traversal by default.
Launcher settings remain explicit.
