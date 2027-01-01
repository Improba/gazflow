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
