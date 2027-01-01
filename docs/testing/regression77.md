# Regression checks for transient refinement and acoustic transfer

A successful regression test means that the checked quantities stayed
within their recorded bounds. The [validation matrix](../science/validation/README.md)
reports scientific acceptance separately. A smaller error can still exceed
the physical target, and an interrupted comparison has no paired verdict.

## What the audit covered

The review followed the live Rust checks for the two ramps and the loop,
the independent Python scoring of the loop and the archived tree and loop
tests. It looked for assertions that required a past error to recur, failed
to bound deterioration or allowed an incomplete comparison to pass.
Coverage is limited to these synthetic transients. The work changes tests
and validation tooling only. The solver, its defaults, the frozen inputs,
the raw results and the scientific thresholds are unchanged.

| Case and evidence | Live checks | Historical finding |
|---|---|---|
| [57, analytical inlet wave and numerical grid comparison](../science/model/adaptation57.md#ramp-results) | [Four runs](../../back/crates/gazflow-core/tests/transient_adaptation57.rs) must retain their grids, time steps, integrator and mass balances. Bound each maximum inlet flow error by its published value and keep the strict decreases for combined refinement and for the three common-time quantities. | At 2 s, doubling the stressed pipe's cell count raised the maximum error from 0.781050 to 0.795407 kg/s. A future reduction at that step is admissible. |
| [68, numerical agreement between five runs](../science/model/refinement68.md#results-on-the-2-km-pipe) | The [ramp test](../../back/crates/gazflow-core/tests/transient_refinement68.rs) recomputes pilot and control gaps from both node pressures, both pipe end flows and inventory at departure and every pilot endpoint. Check maxima, local contraction, marks and verdicts on both axes. | The spatial control exceeded the flow and inventory thresholds. One temporal inventory increment failed to contract. The overall verdict was unresolved. |
| [69 and 75, analytical travel delays](../science/validation/holdout69/README.md) | [Tree](../science/validation/holdout69/test_score.py) and [loop](../science/validation/holdout69/test_loop.py) archive tests verify input and output hashes and historical verdicts. The [loop scorer](../science/validation/holdout69/loop.py) checks every port, including prescribed leaf flows, before scoring the 15 free signals. | On the loop, flow at the `J-05` end of `diagonal` exceeded 5% of its analytical excursion. The maximum absolute inventory error was 0.007018 kg against 0.001 kg. |

For the four inlet errors in 57 and the twelve maxima in 68, the regression
ceiling includes half a unit in the last published decimal place, or
0.0000005 in the corresponding SI unit. This allowance applies only to
comparison with the rounded tables. The numerical verdict in 68 still
uses 5 Pa, 0.001 kg/s and 0.001 kg on the unrounded control gaps.
The ramp permits at most the single temporal inventory non-contraction
and no reversals. Constructed [posterior tests](../../back/crates/gazflow-core/src/transient/adaptation/posterior.rs)
exercise local oscillation, stagnation, growth and nonfinite increments
even if the ramp improves.

## Loop invariance and interrupted runs

The [transfer test](../../back/crates/gazflow-core/tests/support/acoustic_transfer.rs)
validates every completed run independently, including an unpaired baseline.
It checks the 25 m mesh, the initial state, all 80 accepted endpoints at
125 ms, TR-BDF2 without reductions, finite pipe states, fixed pressure,
nodal balances within 10⁻⁸ kg/s and step and cumulative mass defects
within 10⁻⁷ kg. The [protocol](../science/validation/holdout69/protocol75.md)
requires differences at most **0.001 Pa, 10⁻⁸ kg/s and 10⁻⁷ kg**. The
`pass` field in the default-tolerance records uses those limits.

* The four representation changes must meet all three limits.
* For the two scaling trials at 10⁻⁸ Newton tolerance, the regression
  ceilings are the recorded maxima rounded outward in the protocol,
  0.000358 Pa, 1.5172 × 10⁻⁷ kg/s and 1.3626 × 10⁻⁷ kg. Check each
  component separately. Either or both failed quantities may improve.
* The combined scaled run at 10⁻¹⁰ must complete and meet all three
  invariance limits. At 10⁻¹¹ the same rule applies if it completes.
  Only the transformed 10⁻¹¹ run may exhaust 80 steps between the
  [published stop](../science/validation/holdout69/transfer75.md#representation-and-linearity)
  of 9.89278238 s inclusive and 10 s exclusive. The replay API returns
  only the stop time for an unfinished run. Its partial trajectory
  cannot support a comparison. An earlier stop or any other error fails.

The [original trace](../science/validation/holdout69/loop75.txt) retains
both scaling failures and the interruption. The live test also exercises
improved, excessive and invalid maxima and invalid stop times on constructed
inputs. The offline scorer accepts an exact trace and rejects missing,
nonfinite or unbalanced port data.

## Reproduction

Run the short checks from the repository root with the backend image
available. The two longer reserved tree campaigns remain opt-in.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_adaptation57 --test transient_refinement68 --test transient_holdout69 \
  -- --test-threads=1
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --lib transient::adaptation::posterior
python3 -B -m unittest discover -s docs/science/validation/holdout69
```

Follow the [loop reproduction procedure](../science/validation/holdout69/transfer75.md#reproduction)
to score a fresh trace separately. The analytical scorer exits with status 1
on the archived trace. Inspect its failed signals and inventory directly.
