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
