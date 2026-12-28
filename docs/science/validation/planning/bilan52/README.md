# GazFlow on 582 nodes · What portion of the error comes from the sum of flows?

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

On profile B, demand peak occurs from 6 h to 9 h. Regulator 6 opens, then returns to its setpoint. The two mode change steps together contribute 0.76 µg to the initial 100.73 µg defect in maintenance. Reduction of flows at boundaries alone explains approximately 1.02 µg of error with the independent balance.

[Pre-replay criterion](critere.txt) · [Decomposition of the four days](decomposition.json) · [Comparison of the two solvers](comparaison.json) · [Initial experiment](../replan50/README.md)

## 1. Separate pipes, nodes, and arithmetic

Flows are positive toward the interior of the network at injection points and oriented from inlet to outlet in each pipe. For each accepted Euler step of duration Δt, we record

- ΔM as the inventory variation, computed pipe by pipe from the differences in volumetric mass at both ends, multiplied by half the geometric volume of the pipe at a cell,
- P as the sum of incoming minus outgoing flows at pipe ports, multiplied by Δt,
- E as the sum of nodal injections minus fuel consumption, multiplied by Δt.

The [reader](decomposer.py) starts from the published binary values, uses 62 significant decimal digits, and reads lengths and diameters from the XML. It reconstructs the duration from the journal dates. Shortened time steps may lose a few bits during this subtraction. The identity ΔM − E = (ΔM − P) + (P − E) separates the contributions from pipes and nodes. It does not alone identify the cause of the residuals of each equation. The grouping hours are those at the end of each time step. Projections with `math.fsum` are arithmetic diagnostics.

| Cumulative J2 in µg | ΔM − P | P − E | ΔM − E | Old solver | Compensated sum |
|---|---:|---:|---:|---:|---:|
| A, maintenance | 83.326 | −1.281 | 82.045 | 83.016 | 82.045 |
| A, increase | 98.420 | −1.450 | 96.969 | 97.941 | 96.970 |
| B, maintenance | 100.733 | −1.030 | 99.702 | 100.727 | 99.697 |
| B, increase | 99.755 | −1.282 | 98.473 | 99.518 | 98.468 |

On branch B, the two main contributions in the pipes are those from `pipe_278` and `pipe_275`, respectively, +35.63 and +24.13 µg. The cumulative ΔM − P alone exceeds 100 µg. The protocol's threshold is set on the global defect. Falling below this threshold does not guarantee that each component has decreased.

## 2. Check what changes in the engine

The [charge exchange calculation](../../../../../back/crates/gazflow-core/src/transient/study.rs) extends Neumaier's compensated sum to continuity demands close to rounding. The continuity tolerance here is 10⁻¹⁴ and the relative tolerance is 2 × 10⁻¹³. The Newton [policy](../newton50/README.md), equations, and convergence criteria remain unchanged. For the two default tolerances, the forward path remains active. The inventory variation is still computed separately. The correction follows hydraulic resolution and does not aim to minimize ΔM − E by fixing the value of one of the two terms.

The base `be49148` reproduces the 2,308 time steps from the previous campaign. The [comparator](comparer.py) verifies that inputs, states, flows, station consumption, modes, clocks, and final ratio, including rejections, remain identical. It treats exchanges, defect per step, and their cumulative values separately. Computation times and peak memory are excluded from identity comparison. Both engines restart from the same archived state at midnight, including the prior cumulative.

The criterion set before replay compares the sum over J2 of the absolute values of the differences between the published net mass at each step and E, in µg. The right column gives the ratio of the two sums before rounding.

| Implementation | Before (µg) | After (µg) | Reduction factor |
|---|---:|---:|---:|
| A, maintenance | 2.02202 | 0.00030 | 6814 |
| A, increase | 2.02202 | 0.00027 | 7595 |
| B, maintenance | 2.03398 | 0.02258 | 90 |
| B, increase | 2.04986 | 0.03757 | 55 |

The four sums decrease. The error supplement on B includes uncertainty in duration reconstruction. The signed sum of defects per step and the difference of cumulative values at the two ends of J2 remain both below 100 µg with compensation. The margin of 0.30 µg for branch B is small. It does not represent either the measurement uncertainty or the discretization error.

**Profile B is rejected for economic classification.** The 578 time steps not accepted after two rejected attempts do not restore the 576 dates to 150 s. The check covers the four simulated realizations of J2. The first day and the forecast choices are retrieved from archives. This replay is neither a field measurement, nor a full program validation, nor a comparison with SIMONE.

## 3. Reproduce

The [quick tests](test_bilan.py) use included results.

```sh
python3 -B -m unittest -v test_bilan.py
```

For the long replay, follow the [reference construction at 150](../replan50/reproduction.md). Keep the same steady-state `/steady` and the same midnight archive `/actual` for the four configurations. In two separate copies, that of `be49148` and the version of this experiment, add the examples `replan50.rs` and `replan50b.rs` from the previous correction package. Preserve the production code for each version. In each backend container with two Rayon processes, starting from `back/`, mount the output folder specific to the version under `/sortie`.

```sh
set -eu
cargo build --offline --locked --release -p gazflow-io --example replan50 --example replan50b
for cas in a b
do
  mkdir -p "/sortie/$cas"
  exe=target/release/examples/replan50
  if test "$cas" = b; then exe=target/release/examples/replan50b; fi
  "$exe" /steady actual_hold /actual > "/sortie/$cas/actual_hold.jsonl" &
  maintien=$!
  "$exe" /steady actual_quarter /actual > "/sortie/$cas/actual_quarter.jsonl"
  wait "$maintien"
done
```

Then mount the two outputs under `/ref` and `/new`. The time step fingerprints from the base must match those of `replan50`. The comparison durations vary according to the node and the load.

```sh
set -eu
p=/app/docs/science/validation/planning/bilan52
python3 -B "$p/decomposer.py" dat/GasLib-582-v2-20211129.net "$p/../replan50" /ref/a /ref/b > /tmp/decomposition.json
python3 -B "$p/comparer.py" /ref /new > /tmp/comparaison.json
```

## 4. Does the result hold on 4,197 nodes?

The [adjusted day of nomination 1590](../../transient/c05/nomination50/README.md#accuracy-and-inventory-reconstruction) uses the same tolerances. The [check](grand_reseau.py) compares the 324 observed states in the two runs, with identical program and initial state. Excluding exchanges and balance errors, all published columns are identical. The 23 rejected attempts and the 671 stages are preserved. This check does not cover internal fields absent from the run.

| 24-hour measurement | Reference | Compensated replay |
|---|---:|---:|
| Final internal defect (µg) | −1.008 | −1.782 |
| Final defect recalculated from linepack (µg) | +0.831 | −0.092 |
| Absolute maximum recalculated for time step purposes (µg) | 8.644 | 8.382 |
| Integration with two Rayon processes (s) | 185.35 | 196.04 |

The final internal defect value **increases** in this case. Both calculations exceed the 100 µg threshold. The network restores the linepack to within 1.4 mg and respects the study pressures. It still violates 38 maxima and one original minimum at each time step end. The [durations](grand_reseau.json) are individual observations, excluding consignment search and preparation, under uncontrolled load. Their difference cannot be attributed to summation.

Restart the [large network procedure](../../transient/c05/nomination50/README.md#calculation-reproduction) on the original solver. Keep `strict.json`, `ajustement.json` and `adjusted.json` under `/avant`. On the new solver, exactly reuse the same command `jour-strict` from the last calculation, the same network, and the same initial state. Write only the new `adjusted.json` under `/apres`.

```sh
python3 -B /app/docs/science/validation/planning/bilan52/grand_reseau.py /avant /apres
```
