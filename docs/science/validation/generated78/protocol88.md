# Fresh tangents and implicit endpoint refinement

This diagnostic follows the known [original failures](README.md) and
[second tolerance experiment](tolerance.md). The working hypothesis is
that an approximate Newton solve can break similarity even when the
discrete equations have similar roots. It predicts better agreement
between transformed networks, with substantial errors against analytical
travel delays still present at the original resolution.

Run the [original protocol](protocol.md) twice in the same build with
all 24 cases, all seven transformations including the baseline, the same
TR-BDF2 calendar, tolerances (10⁻⁸ and 10⁻¹²), iteration limits and scorer.
Compare the ordinary policy and an opt-in passive solve with a current
tangent for every Newton direction. In the latter, after convergence,
try at most one more correction when the iteration budget allows and any
row satisfies `|F_i| > 8 ε (|J| |x|)_i` in scaled coordinates. Here ε is
2⁻⁵². Keep all existing tests on the step, pressure domain, residuals and
Armijo decrease. Keep the accepted state if correction fails. This paired
test evaluates the combined policy. It cannot separate the effects of
factor reuse, variable scales, stopping or rounding.

Require 168 complete runs per policy and all original checks. Report
representation (72 pairs), geometry (48), signed amplitude (24), balance
and analytical failures separately. Compare the maximum gaps and count
numerical factorizations on completed steps. Preserve interruptions,
unavailable comparisons and failed probes. Keep all criteria, including
5% for individual signals and overshoot and 1 g for inventory. Use the
[explicit dead-end treatment](ports.md). No case selection, tolerance
adjustment, alternate mesh or claim of improved field accuracy follows.
