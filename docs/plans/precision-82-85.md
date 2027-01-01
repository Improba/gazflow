# Wave resolution, engineering diagnostics and solver cost

Reference `348d5158`. Retain the five-minute hosted core job, run campaigns
locally in Docker and keep the existing physical limits and production
defaults. Preserve the negative [previous results](consolidation-76-81.md).

| Work package | Change | Evidence required |
|---|---|---|
| 82 | Rank admissible mesh and time increments by predicted TR-BDF2 amplitude and phase errors for linear acoustics. | [Frozen experiment](../science/validation/dispersion82/protocol.md), known cases and a reserved loop. Include a same-step control. Compare to independent travel delays. |
| 83 | Explain what the saved pressure curve can and cannot show. | Test partial runs, missing observations, extrema omitted from output and resolution warnings. Keep the existing API. |
| 84 | Separate the responsibilities of the implicit stage solve. | Keep restart, mode selection, rejection order and cost scopes. Compare the 25 logged trajectories of 80, including negative outcomes, and D14 full-series fingerprints. |
| 85 | Reduce repeated work in the Colebrook part of assembly, including first derivatives. | Compare against five unconditional updates, bit for bit in every lane. Count iterations on the existing Reynolds and roughness sweep. Check the derivative of the implicit law separately. |

## Performance decision

Repeat the [paired D14 study](../science/validation/benchmarks/d14-full-networks/consolidation81/README.md)
with the previous release as the reference. Use one worker on CPU 16 on
the same host, both storage laws, an excluded warm-up pair and eight
alternating measured pairs per law. Require the complete simulation
identity for every run. Report all timing ratios and preserve the 20%
median regression limit and the 2 s absolute objective. Do not equate
an operation count with a network speedup. Avoid any new tuning based
on network names. Check the four Rust crates, frontend and science
documentation locally. No field or commercial comparison is implied.

## Results

* [82, analytical validation](../science/validation/dispersion82/README.md).
  On six constructed cases the chosen grids improve all 70 local errors
  and all six inventory errors against both controls. Compared with the
  same-step control they use 13% to 14% fewer cells. Compared with grid E
  they take smaller steps. The known cases retain 15 of 55 signals above
  5%, down from 22. Only the known loop meets every target. The reserved
  loop fails on inventory at 1.009170 g. Its absolute front width errors
  are larger than on E.
* [83, pressure diagnostics](../testing/transient83.md). The web client
  distinguishes reduced output from a partial run and checks stream
  progress. OpenAPI now describes the live ticket's existing mesh field.
  An isolated Chromium render at 375 and 1280 pixels covered omitted
  extrema. It did not exercise a live server connection.
* [84, stage extraction](../architecture/stage84.md). Against `348d5158`
  all 25 trajectory records and ten gap reports in [80](../science/validation/precision80/README.md)
  matched byte for byte. All ten expected inverse Courant refusals held.
  Both C5 diagnostics passed in the validation profile.
* [85, Colebrook](../science/validation/benchmarks/d14-full-networks/friction85/README.md).
  The arithmetic sweep used 14,488 updates instead of 17,955. The stopping
  rule requires identical bits in the primal and every first derivative.
  Types without an exact comparison keep the five original updates.

### Network timing and software checks

[GasLib-135](../science/validation/benchmarks/d14-full-networks/friction85/README.md)
preserved the complete trajectory fingerprints, balances and counters
for both storage laws in 36 executions. Both medians passed the 20%
regression limit and missed 2 s. Neither law showed a consistent gain
in paired times. No change to scheduling or thread defaults follows.

Local Docker checks covered all four Rust crates (1,051 passed and 60
ignored), the targeted native and planning checks (185 passed), strict
Clippy, 441 frontend tests, TypeScript, lint and the production web
build. The native checks covered selected targets. They did not repeat
the entire workspace with Ipopt. The extended Python suites run locally.
The hosted workflow retains its single five-minute core job.
