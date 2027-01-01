# Generated acoustic networks

[Predeclared protocol](protocol.md) · [Frozen cases](inputs.jsonl) · [Rust experiment](../../../../back/crates/gazflow-core/tests/generated_networks.rs) · [Independent score](score.py)

**The campaign fails the analytical and scaling criteria.** All 72 changes
of representation preserve the solution within the specified budgets.
Only one of 48 geometrically scaled pairs passes, and none of the 24
changes in signed load amplitude passes. All 24 original cases exceed both
the 1 g inventory limit and the 5% local error limit on at least one signal.

A [secondary Newton tolerance control](tolerance.md) meets the gap limits
on 53 of the same scaling and inversion pairs. The other 19 pairs are
unavailable. The analytical discrepancies persist on every completed baseline.

## Scope

The [generator](generate.py) draws dimensions, tree parents and load
magnitudes. The 12 graphs cover trees, rings, parallel paths and ladders.
Each has one fixed pressure and two loads that change sign. The [protocol
and case list](protocol.md) were frozen in `920ac585`. No case was used to
select solver settings. The evidence concerns linear lossless acoustics
with isothermal storage. Real gas, equipment, field accuracy and numerical
convergence require separate tests.

The paired checks include all pipe points. The analytical comparison uses
nodal pressures, free endpoint flows and the total inventory. Six flows at
[dead ends](ports.md) are fixed at zero by conservation. The full report
retains the original scorer's diagnostics for these ends as well.
The [control tests](test_generated78.py) check that explicitly entering
the implicit zero loads leaves every analytical sample unchanged.

## Representation and scale

All [168 runs](trace.log.gz) reached 80 accepted steps without reductions
and exhibited a free flow reversal. The largest nodal imbalance was
3.56 × 10⁻¹⁵ kg/s or less. The largest absolute step and cumulative mass
defects were 3.85 × 10⁻¹⁰ and 3.52 × 10⁻⁹ kg respectively.

The table reports maximum absolute differences over all pairs after
transforming the original solution. The limits are 0.001 Pa, 10⁻⁸ kg/s
and 10⁻⁷ kg. Relabelling includes reversing storage order. The combined
case also reverses every pipe. The final row multiplies all injections
by −1.5.

| Change | Pairs | Within gap budgets | Pressure (Pa) | Flow (kg/s) | Mass (kg) |
|---|---:|---:|---:|---:|---:|
| relabel | 24 | 24 | 5.59e-09 | 6.48e-12 | 3.64e-12 |
| reverse | 24 | 24 | 6.05e-09 | 5.58e-12 | 7.28e-12 |
| combined | 24 | 24 | 6.05e-09 | 6.48e-12 | 7.28e-12 |
| half | 24 | 1 | 0.00138 | 2.01e-07 | 7.1e-08 |
| double | 24 | 0 | 0.000408 | 1.02e-06 | 9.42e-07 |
| invert | 24 | 0 | 0.00058 | 3.65e-07 | 1.74e-07 |

Every rejected pair exceeds the flow budget. Three half-size cases also
exceed the pressure limit. Nineteen double-size cases and two inverted
loads exceed the mass limit. The only passing geometric pair is
`ring-0-pulse` at half size. Its original flow and pressure histories
still miss the analytical target. The budgets are absolute in the
transformed units, so doubling the dimensions also tightens the relative
requirement on mass and flow. The experiment does not isolate a cause.

## Accuracy against the delay solution

Among the free signals, 100 of 267 exceed the local limit under the swing
and all 267 do under the pulse. Across both loads this affects 112 pressure
and 255 flow signals. The maximum absolute discrepancies are 1,078.41 Pa
and 0.55805 kg/s. In 11 cases an overshoot outside the analytical range
exceeds 5% of the signal's peak absolute excursion from rest. The inventory
error compares the computed stock with the integral of the analytical net
injection. A small internal defect alone cannot bound this error.

| Case | Signals over budget | Peak error | Overshoot | Mass error (kg) |
|---|---:|---:|---:|---:|
| tree-0-swing | 2/13 | 5.983% | 1.059% | 0.039213 |
| tree-0-pulse | 13/13 | 26.447% | 8.122% | 0.078130 |
| tree-1-swing | 6/15 | 8.629% | 1.291% | 0.012132 |
| tree-1-pulse | 15/15 | 28.370% | 4.505% | 0.034661 |
| tree-2-swing | 6/17 | 7.221% | 1.812% | 0.019380 |
| tree-2-pulse | 17/17 | 26.194% | 9.529% | 0.057608 |
| ring-0-swing | 2/15 | 6.261% | 1.972% | 0.003930 |
| ring-0-pulse | 15/15 | 25.477% | 2.377% | 0.016736 |
| ring-1-swing | 5/18 | 6.473% | 1.629% | 0.006228 |
| ring-1-pulse | 18/18 | 29.262% | 8.042% | 0.030868 |
| ring-2-swing | 7/21 | 11.129% | 5.403% | 0.004302 |
| ring-2-pulse | 21/21 | 24.666% | 11.136% | 0.042044 |
| parallel-0-swing | 1/17 | 11.733% | 1.627% | 0.002443 |
| parallel-0-pulse | 17/17 | 26.432% | 8.130% | 0.019314 |
| parallel-1-swing | 15/22 | 9.630% | 2.635% | 0.007070 |
| parallel-1-pulse | 22/22 | 29.754% | 12.715% | 0.047471 |
| parallel-2-swing | 9/27 | 7.901% | 0.896% | 0.007401 |
| parallel-2-pulse | 27/27 | 27.521% | 7.160% | 0.036921 |
| ladder-0-swing | 10/26 | 7.189% | 2.594% | 0.004186 |
| ladder-0-pulse | 26/26 | 31.955% | 7.698% | 0.039620 |
| ladder-1-swing | 24/34 | 11.389% | 2.652% | 0.007064 |
| ladder-1-pulse | 34/34 | 27.706% | 7.583% | 0.056637 |
| ladder-2-swing | 13/42 | 11.148% | 2.573% | 0.002971 |
| ladder-2-pulse | 42/42 | 30.761% | 9.332% | 0.009611 |

## Reproduction

From the repository root, run the tests and rescore the archive with
Python 3.11 or later. The scorer exits with status 1 for the archived
failures. Omit `--summary` to print the full JSON report
including failed probes, paired maxima and balance checks. A successful
test of the scorer does not imply a successful physical comparison.

```sh
dir=docs/science/validation/generated78
python3 -B "$dir/test_generated78.py"
python3 -B "$dir/score.py" --summary
```

The default Rust suite checks the source and terminal mappings on all
graphs and runs one signed permutation pair for eight steps. To repeat the entire
experiment, run the selective data collection test in Docker. Only the
Python scorer decides whether the campaign passes.

```sh
python3 -B scripts/cpu/budget.py --workers 1 -- \
  cargo test --locked --profile validation -p gazflow-core --test generated_networks \
  emit_generated_networks -- --ignored --nocapture --test-threads=1 > /tmp/generated78.log
python3 -B docs/science/validation/generated78/score.py /tmp/generated78.log
```

The archive contains just the lines beginning with `G78 `. Each successful
run records the balance maxima and reversal check. Baselines include
all nodal pressures, pipe end flows and inventory at 81 times. Other
runs record maximum pressure, flow and inventory differences in that
order. The archive SHA-256 is
`f5e1aa5931564d78774d358bb166292bee15f38efc1f6b19a14ca77a7c1ec3c6`.
