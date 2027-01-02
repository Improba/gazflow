# Planning the implicit grid within a work budget

[Protocol frozen at `4f58e916`](protocol.md) · [Reserved graphs](reserved.jsonl) ·
[Rust planner](../../../../back/crates/gazflow-core/src/transient/dispersion.rs) ·
[Replay](../../../../back/crates/gazflow-core/src/transient/study/tests/waves.rs) ·
[Audit](audit.py)

**The primary prediction fails on one of 28 cases.** At the higher
budget the planner reduces pressure, flow and inventory errors and
cell-steps against E on all 28 cases. Only 9 pass the absolute screens,
up from 8. Both reserved networks still fail. Treat this as experimental
guidance for selecting trials.

## Choosing a grid

Use the opt-in planner only for linear, frictionless, horizontal,
constant-speed acoustics without events. Declare the important frequencies
and candidate full steps before examining a trajectory. Include all pipe
lengths, forcing knots, compulsory outputs, zero and the end. Use times
aligned exactly with the step. The example uses a 1 s history and two
pipes. With a ceiling of 703 cell-steps, 16 Hz misses the budget by one.

```rust
use gazflow_core::transient::dispersion::Screen;

let screen = Screen {
    speed_m_s: 400.,
    lengths_m: &[625., 12.],
    dates_s: &[0., 0.5, 1.],
    frequencies_hz: &[0.25, 1.],
    min_step_s: 0.001,
    max_cells: 1024,
    max_steps: 128,
};
let steps = [1. / 8., 1. / 16.];
let plan = screen.plan(&steps, 703).unwrap();
assert_eq!(plan.cell_steps(), 184);
assert_eq!(screen.plan(&steps, 704).unwrap().cell_steps(), 704);
```

For each trial step h, `assess_step(h)` generates one cell cap H and
returns either a refusal or a score on the realized partitions. For
sound speed c, duration T and lengths Lᵢ,

    H = (2 − √2) c h / (1 + 10⁻⁶)
    work = (T/h) Σ ceil(Lᵢ/H).

The box spatial derivative partly cancels the leading TR-BDF2 phase
lag. [Exact cancellation of that term](../waves105/protocol.md)
would require a cell longer than the strict inverse Courant limit.
A cap just below this limit targets low lag and low cell count. Integer
rounding can leave short pipes well below the cap. The planner ranks
feasible candidates by the [worst sampled complex error rate](../dispersion82/README.md#why-the-scores-change)
including damping, then by work and input order. A smaller cell can
reduce damping while increasing lag. The search makes no claim to a
global optimum.

If `plan` returns `None`, inspect `assess_step` and `cell_steps` for each
trial. Apply a selected grid [as in 82](../dispersion82/README.md#using-the-screen).
The solver still checks the strict floor. The small clearance assumes
constant speed at every stage and no shortened steps. Avoid using it for
variable gas properties, convection, adaptive stepping or active devices.
No default changes.

## Work and predicted error

On the 26 historical cases, C and D use the same time step. D halves
the cap of C. E keeps the mesh of D and halves the time step. The P
and Q budgets are respectively D and E **per case**. At the D budget,
32 Hz is too expensive. At the E budget it fits. The 64 Hz option
exceeds 320 steps in both searches. The limiting sampled mode is 2 Hz.
The table reports aggregate work over the 26 cases and the range of
predicted time lag and amplitude loss after 10 s of free propagation.

| Grid | Rate (Hz) | Cell cap (m) | Cell-steps | Lag (ms) | Loss |
|---|---:|---:|---:|---:|---:|
| D | 16 | 7.249 | 2,014,240 | 198.4 | 18.58% |
| C | 16 | 14.498 | 1,014,080 | 78.4 to 116.3 | 19.15 to 19.41% |
| P | 16 | 14.645 | 1,000,640 | 78.4 to 116.3 | 19.15 to 19.41% |
| E | 32 | 7.249 | 4,028,480 | 20.2 | 2.74% |
| Q | 32 | 7.322 | 3,979,520 | 18.7 to 20.2 | 2.74% |

The P saving is 50.3% against D but just 1.33% against C. Q saves
1.22% against E. D was a control for spatial refinement in
[105](../waves105/README.md), so its comparison with P overstates the
benefit of automation over an informed grid choice. Cell-steps omit
the cost of matrix assembly, factorizations and outputs. No runtime
speedup follows from these counts.

## Accuracy against independent analytical delays

The [delay solution](../holdout69/acoustics.py) and solver share the
linear physical assumptions. Compare at 32 Hz over 10 s, interpolating
between solver endpoints. These are synthetic verification cases.
All 140 trajectories complete with 140 numerical factorizations.
All imposed pressures match exactly, and nodal residuals stay within
1e-8 kg/s. Maximum step and signed cumulative mass defects are below
7.04 × 10⁻¹² and 9.06 × 10⁻¹¹ kg in absolute value. Those small residuals
can coexist with large inventory errors.

### Historical cases

Maxima cover all 26 cases. Excess is the maximum excursion beyond the
reference range as a fraction of each signal's exact excursion from
rest. Limits remain 5% for both point error and excess, and 1 g for
inventory.

| Grid | Pressure (Pa) | Port flow (kg/s) | Inventory (g) | Excess | Failed signals / 556 | Failed inventories / 26 | Strict passes / 26 |
|---|---:|---:|---:|---:|---:|---:|---:|
| D | 837.62 | 0.3591 | 43.12 | 8.04% | 310 | 26 | 0 |
| C | 669.72 | 0.3089 | 23.04 | 6.93% | 281 | 25 | 0 |
| P | 656.21 | 0.3062 | 22.70 | 6.65% | 281 | 25 | 0 |
| E | 412.29 | 0.1914 | 9.20 | 3.92% | 251 | 18 | 8 |
| Q | 404.56 | 0.1880 | 8.75 | 3.72% | 249 | 17 | 9 |

* P beats D on work and all three errors in 25 cases. On
  `ring-0-pulse` pressure error rises from 179.16 to 182.38 Pa.
  Flow and inventory improve in every case.
* P beats C on work in all 26. Pressure and flow each improve in 24,
  inventory in 25. Bridge worsens by 1.32 Pa and 0.00119 kg/s.
  Pressure also rises by 0.0000032 Pa on parallel-1-pulse, flow by
  0.000038 kg/s on ladder-1-swing and inventory by 0.030 g on
  parallel-1-swing. No strict verdict changes.
* Q beats E on all four measures in every case. Only
  `parallel-1-swing` changes verdict. The inventory error falls
  from 1.047 to 0.979 g, leaving only 0.021 g of headroom on this
  clock. The worst mode score is identical in 24 E/Q pairs and all
  C/P pairs. A limiting pipe can retain its partition while others
  change. This score alone cannot predict a threshold crossing.

At n4 on `tree-0-pulse`, every sampled minimum occurs at 7 s. The
reference reaches 29.95247 bar absolute, a drop of 47.53 mbar.
Low settings strictly between that minimum and the numerical minimum
could be missed. The disputed width is 8.38 mbar on D, 6.70 on C,
6.56 on P, 4.12 on E and 4.05 on Q. The extra reduction from E to Q
is below 0.08 mbar. Even Q leaves 8.5% of the reference drop in doubt.
No operating margin or measurement uncertainty is supplied.

### Independent reserved networks

Both networks support the **relative** P versus D prediction. Each
also improves in work and all three errors from C to P and E to Q.
Across the two cases, work falls from 116,640 (D) or 59,040 (C) to
58,240 (P), and from 233,280 (E) to 231,360 (Q). All ten inventories
fail. The [105 failures](../waves105/README.md#reserved-evaluation-failed)
remain separate.

| Grid | Delta Pa | kg/s | g | Failed / 19 | Bowtie Pa | kg/s | g | Failed / 23 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| D | 345.24 | 0.2324 | 26.04 | 14 | 261.51 | 0.1625 | 19.11 | 13 |
| C | 320.91 | 0.1717 | 13.18 | 9 | 171.83 | 0.1091 | 8.72 | 3 |
| P | 315.01 | 0.1690 | 12.20 | 8 | 166.00 | 0.1072 | 8.47 | 2 |
| E | 201.02 | 0.1156 | 3.74 | 5 | 98.01 | 0.0650 | 2.90 | 0 |
| Q | 195.90 | 0.1132 | 3.57 | 5 | 97.49 | 0.0645 | 2.79 | 0 |

All 30 directed crossings at n1 have unique brackets containing the
exact time. None is unresolved. Both networks give the following
signed offsets at the precision shown. Negative values mean earlier
or narrower than the 1.625 s midpoint or the 400 ms reference width.

| Grid | Bracket (ms) | Midpoint error (ms) | Width error (ms) |
|---|---:|---:|---:|
| D | 62.5 | −5.213 | −2.277 |
| C | 62.5 | −0.244 | −3.594 |
| P | 62.5 | −0.096 | −3.217 |
| E | 31.25 | −0.029 | −3.957 |
| Q | 31.25 | −0.017 | −3.722 |

The first fronts meet the 62.5 ms midpoint and 125 ms width limits.
P improves midpoint timing against D but increases the absolute width
error. The brackets still span a full step. This comparison cannot
establish accuracy at later reflections, between samples or in a
switching network.

## Reproduction

Run at repository root with the backend Docker image available under the
[CPU budget](../../../testing/cpu-budget.md).

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation -p gazflow-core --lib budget_uses_realized_cells_and_whole_calendar
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation -p gazflow-core --lib budget_implicit_waves -- --ignored --nocapture --test-threads=1 > /tmp/waves110.log
python3 -B docs/science/validation/waves110/test_audit.py
python3 -B docs/science/validation/waves110/audit.py /tmp/waves110.log
```

Append `--json` to the last command to retain per-case trials, refusals,
mode rates, rejected signals and individual crossing brackets. Expect
exit status 1 for the counterexample and retained failures. Malformed
or incomplete logs raise an exception.
