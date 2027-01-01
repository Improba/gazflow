# Consolidation, work packages 76 to 81

Use `050e4db3` as the local reference. Keep physical defaults, acceptance
limits, historical failures and thread budgets. Run the extended suite
locally. GitHub retains one core job with a five-minute deadline.

| Package | Deliverable | Acceptance evidence |
|---|---|---|
| 76 | Separate transient step orchestration from trial, rejection and acceptance logic | Compare raw trajectories on the frozen 69 cases and full D14 fingerprints. Exercise restart and event tests. |
| 77 | Review assertions tied to specific historical failures | Demonstrate a passing control and bounded negative cases. Keep archived observations independent of current quality requirements. |
| 78 | Generalize topology and scaling checks | Follow the [frozen protocol](../science/validation/generated78/protocol.md). Report representation, similarity and analytical accuracy separately. |
| 79 | Reduce the memory required for five numerical replays | Explicit opt-in and preflight limit, compare diagnostics with full retention and measure peak resident memory in separate processes. |
| 80 | Measure unresolved excursions and test joint space and time refinement | Follow the [frozen protocol](../science/validation/precision80/protocol.md). Preserve unsuccessful probes and inverse Courant refusals. |
| 81 | Reduce repeated work in the transient solver | Profile before choosing a change. Verify identical outputs before interpreting times. |

## Local timing protocol

Use the release D14 transient benchmark on the published GasLib-135
nomination with its synthetic demand ramp, one worker, default Newton,
embedded adaptive TR-BDF2, 300 s maximum and all outputs. Compare
isothermal storage and a second run with thermal relaxation. Collect
phase counters in separate instrumented binaries. For timing, use plain
binaries, one warm-up pair and eight measured pairs alternating order,
starting with candidate first after warm-up. Check the full series
fingerprint, balances, terminal state, step counts, solver options and
input identity on every run. Report medians and the range of paired
time ratios. Keep the 2 s objective and 20% regression limit. A noisy
or inconclusive timing difference is not a demonstrated speedup.

These are numerical checks on constructed inputs. Real network geometry
does not turn a synthetic load change into an instrumented experiment.
Neither commercial parity nor general accuracy follows from this campaign.

## Results and decisions

* [Controller](../architecture/transient76.md) and [live regression limits](../testing/regression77.md).
  The [byte comparison](../testing/compare76.py) checks complete logs of
  `transient_holdout69` from the reference and candidate. In each Docker
  workspace run the following command and save its standard output.
  Pass both files to `python3 -B docs/testing/compare76.py before.log after.log`
  from the candidate repository root.
* [Generated network results](../science/validation/generated78/README.md)
  retain all 168 simulations. The [secondary Newton study](../science/validation/generated78/tolerance.md)
  was registered after the primary results.
* [Compact histories](../science/model/memory79.md) are opt-in. Keep full
  retention for independent balance audits and arbitrary probe selection.
* [Rapid reversals](../science/validation/precision80/README.md) favour
  paired refinement on the two trees and the loop. The inverse Courant
  limit and physical acceptance criteria remain unchanged.

```sh
GAZFLOW_HOLDOUT69=1 GAZFLOW_TRANSFER75=1 cargo test --locked --profile validation \
  -p gazflow-core --test transient_holdout69 -- --include-ignored --nocapture --test-threads=1
```

For 32 distinct tree trajectories (6,720 steps), the repeated smoke
trajectory, four indicator records and the 89 loop records, both sorted
logs give SHA-256
`4175e02f8e7f15f36de1925fff2b98d2db54eadfac92720fbf75e6ed93ab1321`.
This compares emitted values, not the working arrays or unsampled states.

The [paired measurements](../science/validation/benchmarks/d14-full-networks/consolidation81/README.md)
cover both storage laws, eight pairs each. All trajectory checks pass.
The time regression gate passes and the absolute two-second goal remains open.
