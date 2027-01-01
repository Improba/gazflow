# Transfer from trees to a loop

[Protocol](protocol75.md) · [Graph and controls](loop75.json) · [Solver test](../../../../back/crates/gazflow-core/tests/support/acoustic_transfer.rs) · [Original output](loop75.txt)

**Reversing pipes preserves the physical solution on this loop.** Agreement
under a change of representation does not establish accuracy. Against the
travel-delay solution, one of fifteen signals and the inventory exceed
the original limits.

## Representation and linearity

The [six-pipe network](loop75.json) splits a wave between paths with
different travel times. The chosen pipe orientation only defines the sign
of flow and the direction in which points are numbered. We compared every
pipe point and node over 81 states, keeping the initial state. The table
gives the largest differences after undoing the transformation.

| Change | Newton tolerance | Pressure (Pa) | Mass flow (kg/s) | Inventory (kg) |
|---|---:|---:|---:|---:|
| Rename | 10⁻⁸ | 0 | 2.22 × 10⁻¹⁶ | 0 |
| Reorder | 10⁻⁸ | 2.33 × 10⁻⁹ | 1.33 × 10⁻¹² | 1.82 × 10⁻¹² |
| Reverse alternate pipes | 10⁻⁸ | 0 | 3.33 × 10⁻¹⁶ | 0 |
| All three | 10⁻⁸ | 2.33 × 10⁻⁹ | 1.33 × 10⁻¹² | 1.82 × 10⁻¹² |
| Multiply injections by −1.5 | 10⁻⁸ | 3.58 × 10⁻⁴ | 1.52 × 10⁻⁷ | 1.36 × 10⁻⁷ |
| All three and scale | 10⁻⁸ | 3.58 × 10⁻⁴ | 1.52 × 10⁻⁷ | 1.36 × 10⁻⁷ |
| All three and scale | 10⁻¹⁰ | 6.81 × 10⁻⁶ | 1.37 × 10⁻⁹ | 6.44 × 10⁻¹⁰ |

Scaling alone reproduces the failure seen with all transformations at
the default tolerance. The separate control at 10⁻¹⁰ meets all three
invariance budgets. At 10⁻¹¹ the transformed run exhausted 80 steps
at 9.89278238 s, short of the required 10 s. It has no paired verdict.
The effect is sensitive to solver stopping criteria. It would be unsafe
to infer a universal tolerance or a performance gain. No production
defaults changed.

## Accuracy at the original settings

The [reference implementation](acoustics.py) takes explicit edge endpoints
and uses a finite delay queue per port. It supports cycles, parallel pipes
and multiple fixed pressure boundaries at the same rest pressure. The
loads start at zero and vary linearly between samples. Integer travel
delays make the trapezoidal mass integral exact in this linear model.
All incoming waves are read before any port publishes the next wave.
Only the [legacy adapter](score.py) relies on the tree naming convention.

| Pressure (Pa) | Flow (kg/s) | Maximum relative error | Maximum overshoot | Inventory (kg) |
|---:|---:|---:|---:|---:|
| 98.894 | 0.04981 | 6.392% | 1.154% | 0.007018 |

Only the flow at the `J-05` end of `diagonal` exceeds 5% of its own
analytical excursion. Inventory error exceeds 0.001 kg. A single grid gives
no convergence order. This test assumes horizontal frictionless pipes,
constant temperature and ideal gas without convection.

## Reproduction

From the repository root, run the [analytical scorer](loop.py) with
`python3 -B docs/science/validation/holdout69/loop.py`. It returns status 1
for this recorded failure. The following commands generate new data.

```sh
python3 -B scripts/cpu/budget.py --workers 1 -- env GAZFLOW_TRANSFER75=1 \
  cargo test --locked --profile validation -p gazflow-core --test transient_holdout69 \
  acoustic_loop -- --nocapture --test-threads=1 > /tmp/transfer75.log
python3 -B docs/science/validation/holdout69/loop.py /tmp/transfer75.log
```

The archive keeps only lines beginning with `A75`. The [offline tests](test_loop.py)
verify the input and output fingerprints, both historical scaling failures,
the interrupted run and the analytical verdict. They also check reflection
at two pressure ports, an exact solution and invalid inputs.

The [live regression tests](../../../testing/regression77.md) allow smaller
errors and a completed 10⁻¹¹ comparison. The `pass` field still reports the
original invariance criteria. An `A75_STOP` line records missing evidence.
Read the analytical score separately, even when the Rust tests succeed.
