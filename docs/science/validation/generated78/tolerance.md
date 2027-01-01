# Secondary control of the Newton stopping tolerance

## Decision before the additional solves

The [primary study](README.md) at 10⁻⁸ failed 47 of 48 similarity pairs
and all 24 inverted loads. This follow-up was chosen after seeing those
results. It is a sensitivity test on known cases, independent of the
primary verdict.

Repeat all seven runs for each of the same [24 cases](inputs.jsonl).
Change only the relative Newton tolerance to 10⁻¹⁰. Use the same initial
conditions, fixed grids, continuity tolerance, 80-step budget and all
[original criteria](protocol.md). Pair each transformation with a new
baseline at 10⁻¹⁰. Compare the results with the archived 10⁻⁸ campaign.
Retain all interruptions and unavailable comparisons. Do not retry at
another tolerance or substitute a different time grid.

For each of the two geometric scales and the −1.5 load multiplier, require
all 24 pairs to complete and satisfy the original balance, reversal and
gap budgets (0.001 Pa, 10⁻⁸ kg/s and 10⁻⁷ kg). Keep representation checks
separate. Report the independent analytical comparisons at 10⁻¹⁰ for
every available baseline, retaining the 5% local error and overshoot
limits, 0.001 kg inventory limit and [dead-end treatment](ports.md).
Tighter algebraic convergence does not imply smaller discretization
errors. This experiment makes no change to default settings.

## Result

**The tighter tolerance improves agreement where both runs complete,
but fails the all-case requirement.** All 35 geometric pairs and 18
inverted loads available at 10⁻¹⁰ pass. Those same 53 pairs failed at
10⁻⁸. The other 19 comparisons are unavailable, including the sole
previously passing half-size case. For representation changes, 52 of 72
pairs are available and all 52 pass.

Of 168 requested runs, 144 reached the end and passed the balance and
reversal checks. The line search could not reduce the scaled residual
in 13 runs. Another 11 reached the 80-step budget early. Five of the
interruptions affected baselines. Even changing the representation can
affect completion, as seen for the first tree under the swing.

| Change | Pairs | Within gap budgets | Pressure (Pa) | Flow (kg/s) | Mass (kg) |
|---|---:|---:|---:|---:|---:|
| relabel | 18 | 18 | 9.61e-07 | 8.12e-10 | 1.6e-10 |
| reverse | 17 | 17 | 1.06e-06 | 3.44e-10 | 6.91e-11 |
| combined | 17 | 17 | 3.9e-07 | 3.25e-10 | 1.46e-11 |
| half | 19 | 19 | 5.81e-06 | 7.71e-10 | 2.76e-10 |
| double | 16 | 16 | 1.95e-06 | 6.12e-09 | 1.39e-08 |
| invert | 18 | 18 | 4.7e-06 | 2.11e-09 | 1.88e-09 |

## Independent analytical check

All 19 completed baselines exceed the inventory limit and the 5% local
error target. The same 273 of 406 free signals exceed their budgets at
both tolerances. Across those 19 cases, changing the Newton tolerance
moves the peak relative error by at most 0.000013 percentage points
and the peak inventory error by less than 1.11 × 10⁻⁷ kg. This control
provides no evidence that tighter Newton convergence resolves the
analytical discrepancies.

The last column follows the row order above. The first three letters
cover representation, the final three cover half size, double size
and inverted load. P means a passing pair, S a stopped variant and U
a completed variant without a complete baseline. An unavailable baseline
has no analytical comparison.

| Case | Signals over budget | Peak error | Overshoot | Mass error (kg) | Six variants |
|---|---:|---:|---:|---:|---|
| tree-0-swing | 2/13 | 5.983% | 1.059% | 0.039212 | `PSS PPP` |
| tree-0-pulse | 13/13 | 26.447% | 8.122% | 0.078130 | `PPP PPP` |
| tree-1-swing | 6/15 | 8.629% | 1.291% | 0.012132 | `PPP PPP` |
| tree-1-pulse | 15/15 | 28.370% | 4.505% | 0.034661 | `PPP PPS` |
| tree-2-swing | 6/17 | 7.221% | 1.812% | 0.019380 | `PPP PPP` |
| tree-2-pulse | 17/17 | 26.194% | 9.529% | 0.057608 | `PPP PPP` |
| ring-0-swing | 2/15 | 6.261% | 1.972% | 0.003930 | `PPP PPP` |
| ring-0-pulse | unavailable | n/a | n/a | n/a | `SSU UUU` |
| ring-1-swing | 5/18 | 6.473% | 1.629% | 0.006228 | `PSP PPP` |
| ring-1-pulse | 18/18 | 29.262% | 8.042% | 0.030868 | `PPP PPP` |
| ring-2-swing | 7/21 | 11.129% | 5.403% | 0.004302 | `PPP PSP` |
| ring-2-pulse | 21/21 | 24.666% | 11.136% | 0.042044 | `PPP PSP` |
| parallel-0-swing | 1/17 | 11.732% | 1.627% | 0.002443 | `PPS PPP` |
| parallel-0-pulse | 17/17 | 26.432% | 8.130% | 0.019314 | `PPP PSP` |
| parallel-1-swing | 15/22 | 9.630% | 2.635% | 0.007070 | `PPP PPP` |
| parallel-1-pulse | 22/22 | 29.754% | 12.715% | 0.047471 | `PPP PPP` |
| parallel-2-swing | unavailable | n/a | n/a | n/a | `SSS UUU` |
| parallel-2-pulse | 27/27 | 27.521% | 7.160% | 0.036921 | `PPP PPP` |
| ladder-0-swing | unavailable | n/a | n/a | n/a | `UUU UUU` |
| ladder-0-pulse | unavailable | n/a | n/a | n/a | `SSS UUU` |
| ladder-1-swing | 24/34 | 11.389% | 2.652% | 0.007063 | `PPP PPP` |
| ladder-1-pulse | unavailable | n/a | n/a | n/a | `USS UUU` |
| ladder-2-swing | 13/42 | 11.148% | 2.573% | 0.002971 | `SPP PPP` |
| ladder-2-pulse | 42/42 | 30.761% | 9.332% | 0.009611 | `PPP PPP` |

## Reproduction

The decision was frozen in `ce933b48`. The [compressed JSON report](tolerance.json.gz)
retains the 168 outcomes, stopping reasons, maxima and analytical probe
failures. To regenerate the raw time series and report from the repository
root, run the following commands. The scorer exits with status 1 on this
campaign. Add `--summary` to print the tables instead of JSON.

```sh
python3 -B scripts/cpu/budget.py --workers 1 -- \
  cargo test --locked --profile validation -p gazflow-core --test generated_networks \
  emit_newton_control -- --ignored --nocapture --test-threads=1 > /tmp/newton78.log
python3 -B docs/science/validation/generated78/score.py --tight /tmp/newton78.log
```
