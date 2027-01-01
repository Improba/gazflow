# Colebrook work and derivatives

## Exact stopping test

The [regular Darcy weight](../../../../model/02-pipe.md) uses at most
five Newton updates for the turbulent closure. Keep the Hofer starting
point, all arithmetic and all branch decisions. If successive values
and **every first derivative** are bitwise identical, reapplying the
same update to these inputs cannot change the state. Equal scalar
values alone are insufficient. Compare signed zeros by their bit
patterns. Second-order dual numbers and other types without this
guarantee run all five updates. This is local to one evaluation,
with no reuse between different flow rates, cells or stages.

The [Rust tests](../../../../../../back/crates/gazflow-core/src/elements/friction.rs)
use 513 Reynolds numbers `2000 × 10^(i/64)` for integer i from 0 to
512 and seven relative roughness values from 0 to 0.9. This stresses
the arithmetic well beyond normal pipe roughness. This is not a
claim that the underlying correlation is physical over that range.

The four derivative lanes include independent Reynolds and roughness
seeds at opposite ends and two zero seeds. Compare the scalar, dual
primal and each derivative with an unconditional five-step evaluation.
Separately check the slopes of the implicit function. Let x = 1/√λ,
r = k/D, b = 2.51/Re and c = 2/ln(10). The relation
`x + c ln(r/3.7 + b x) = 0` gives

```text
S = 2c / (x³ (r/3.7 + b x + c b))
∂λ/∂Re = −S b x / Re
∂λ/∂r  =  S / 3.7
```

All 3,591 evaluations match bitwise. The largest relative discrepancy
from implicit differentiation is 1.18 × 10⁻¹⁵ against 10⁻¹². The
first-order path takes 14,488 updates instead of 17,955 (19.3% fewer)
in the recorded Linux x86-64 validation build. The test checks the
output and the existence of savings, without freezing that histogram.

| Updates | 1 | 2 | 3 | 4 | 5 |
|---|---:|---:|---:|---:|---:|
| Evaluations | 0 | 1 | 1,051 | 1,362 | 1,177 |

From `back/` in Docker, run the derivative sweep and the separate
residual, transition and published chart tests.

```sh
cargo test --locked --profile validation -p gazflow-core --lib elements::friction -- --nocapture
cargo test --locked --profile validation -p gazflow-core --test elements_l4
```

## Full-network timing protocol

Use the [previous D14 driver](../consolidation81/paired.py) with
reference `348d5158` and the candidate. Prepare both binaries as
[before](../consolidation81/README.md#repeat-locally). Run one worker on
the same efficiency core, with phase instrumentation disabled.
Use an excluded warm-up pair and eight alternating pairs per storage
law, all with complete outputs. Reject a mismatch in input, solver
settings, complete series, balances or counters. The two versions
also differ in stage organisation, so a net timing difference cannot
be attributed entirely to the fixed-point check.
