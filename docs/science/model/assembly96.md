# Single-worker implicit box assembly

## Evidence and hypothesis before implementation

The [archived phase counters](../validation/benchmarks/d14-full-networks/consolidation81/phases.json)
from [81](../validation/benchmarks/d14-full-networks/consolidation81/README.md)
measure one instrumented simulation per build and storage law. In the
candidate, assembly consumed 89% and 92% of Newton time respectively.
The Jacobian column below includes the residual computed in that pass.
The scalar column counts only passes without derivatives. Both belong to
assembly, which in turn belongs to Newton. Do not sum overlapping scopes.

| Storage | Newton (s) | Jacobian calls / s total | Scalar calls / s total | Factorization (s) | Linear solve (s) |
|---|---:|---:|---:|---:|---:|
| Isothermal | 5.643 | 584 / 3.167 | 1,092 / 1.866 | 0.0085 | 0.259 |
| Thermal relaxation | 6.548 | 586 / 3.147 | 1,147 / 2.850 | 0.0146 | 0.209 |

Thermal history also costs 2.675 s. These measurements locate a large
expense but do not separate the local constitutive laws from the memory
traffic of assembly. An [older sampling profile](../validation/benchmarks/d14-full-networks/profile-135.txt)
shows Colebrook and spline costs. Its shares cannot be transferred to
this version. Fewer [Colebrook iterations in 85](../validation/benchmarks/d14-full-networks/friction85/README.md)
gave no consistent network timing gain.

**Hypothesis.** When only one worker is available, immediately scattering
each implicit pipe box in mesh order may reduce elapsed time by removing
a temporary write and read and improving locality. With 3,533 boxes, the
above call counts imply 5,921,308 and 6,122,689 box evaluations. The
[compact scratch array](../validation/benchmarks/d14-full-networks/residus-compacts.md)
stages four binary64 values per successful box. Bypassing that array
removes about 379 and 392 MB of logical payload transfers respectively
(32 bytes each way, decimal MB). These are counts at source level.
They exclude error tags and padding and do not estimate traffic to DRAM.
No saving in friction or property evaluations on successful runs is assumed.

## Equivalence and test plan

For fixed state and forcing, box i computes its own residual, scales
and, when requested, derivatives and spatial terms. It reads no assembled
row. Let Sᵢ denote its updates to the global arrays. After initializing
the nodal injections, both schedules apply S₁, S₂, … in the same order.
Induction on i gives the same floating-point inputs to every addition,
including at shared nodes and repeated sparse slots. Terminal signs,
matrix reset, pseudo-time and pressure anchors must remain unchanged.
A scalar pass may read a previously certified cache entry for the same
box under the existing checks. Invalidate the certification before work
and restore it only after successful differentiated assembly.

Limit fusion to systems where every retained cell is an implicit pipe
box, with sequential execution or a one-worker Rayon pool. Retain the
split pass for multiple workers and mixed devices. Test both schedules
on identical data with and without derivatives, a shared node, altered
history, stale scratch, errors and recovery. Compare residuals, scales,
mass balances and the entire sparse Jacobian by bits. Preserve the first
error in mesh order.

Use the [paired D14 procedure](../validation/benchmarks/d14-full-networks/consolidation81/README.md)
for full trajectories under both storage laws. Keep the 2 s objective
and the 20% median regression gate. Report dispersion even if elapsed
times are inconclusive. A combined build measures the net change. The
forced bypasses and synthetic withdrawal ramp provide no validation of
active controls or field accuracy.

## Implementation and local checks

[System assembly](../../../back/crates/gazflow-core/src/assembly/system.rs)
chooses the schedule on each call. Both paths use the same local
[evaluation and scatter functions](../../../back/crates/gazflow-core/src/assembly/system/transient.rs).
The scratch array remains allocated for the split path. On failure,
direct evaluation stops at the first failed box. Later boxes may already
have been evaluated in parallel on the split path, but neither path
publishes a partial Jacobian or authorizes reuse of partial spatial terms.

The [reuse tests](../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
include three parallel pipes with outlet flows of +1, −1 and 10⁻¹⁸ kg/s.
The last contribution would disappear if added before cancellation.
With one and two Rayon workers, the same residual retains that flow
and all compared arrays agree bitwise. The test changes a historical
density, induces failures on two pipes after the first pipe succeeds,
checks the first failing cell and retries with the same work arrays.
Only the split schedule overwrites the deliberately stale scratch entries.
The separate tabulated-gas control checks reused spatial terms against
fresh evaluations, including one representable increment per unknown.

From `back/` in Docker, run the focused suite with

```sh
cargo test --locked --profile validation -p gazflow-core --lib assembly::system::reuse_tests
```

## Network verification

The [D14 comparison](../validation/benchmarks/d14-full-networks/assembly96/README.md)
checks complete simulation outputs before comparing elapsed times. The
candidate includes the other changes of the generality campaign, so the
timings cannot isolate the contribution of the fused pass.
