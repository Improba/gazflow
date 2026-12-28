> English translation. [Original evidence file](propagation-protocole.md) preserved verbatim.

# Causal variant by local conservation, development protocol

Choice made **after opening** of the Yamal D02 results and the counter-test with known start. The reference case is exploratory. The same trajectory no longer constitutes a novel scenario. Freeze this text and the two programs before the first evaluation. Produce a single forecast file, preserve its fingerprint prior to comparison, and do not adjust assumptions to the score.

## Inputs and outputs

Read only the flow from seven noisy channels of [the first trial](README.md). No reading of the reference series, the complete initial state, the suction program, or a restart simulation in the propagator. The complete initial state is derived from the instantaneous adjustment at the first date. Preserve filtering of abnormal pressures and the freshness budget of the window. The method advances upon receipt of line i, re-estimating only the suction curve for the elapsed interval. It does not re-publish any previous date. The propagated state becomes the initial condition for the next interval.

## Propagation

On the ideal, horizontal, and frictionless pipe from the first test, use the mass per unit pressure Vᵢ = A ℓᵢ / c², where ℓᵢ is the average of the two adjacent lengths, with no exterior contribution at the ends. Pressures are at nodes, flows at midpoints of segments, time-shifted by half a time step. Start from the initial flow adjusted to the midpoint of each segment, without half-step correction. The mesh retains the even positions from 0 to 60, then the odd positions from 63 to 121. The time step h equals 5 s, or 288 steps per received interval. The acoustic limit c h / min(Δx) remains below 1.

    a = h λ c² / [2 D A (pᵢ + pᵢ₊₁)]
    q⁺ + a (q⁺)² = q⁻ − a (q⁻)² + h A (pᵢ − pᵢ₊₁) / Δx
    Vᵢ (pᵢⁿ⁺¹ − pᵢⁿ) = h (q⁺gauche − q⁺droite)

The + and − signs indicate half-steps. Directly solve for the positive root and reject non-positive pressures or flows. At the downstream, impose the withdrawal at the half-step. At the upstream, impose a linear pressure evolution between readings and deduce the flow from the first half-cell. Check on each propagation the difference between the total inventory variation and the integral of the boundary flows, ceiling 10⁻⁵ kg. To synchronize flows at the current time, compute the half-step momentum quantity at current pressure, without future readings. Take the time average of the two half-steps. The flow in a section is derived from the incoming flow minus the accumulation in the upstream half of the nodal volume. The pressure derivative is assumed uniform. No direct interpolation of internal observations is included in this law.

## Inversion of withdrawal

With u between 0 and 1 over the interval and q₀, q₁ the two latest readings at the downstream end, impose the smooth family

    q(u) = (1−u) q₀ + u q₁ + 4 u (1−u) [b₁ + (2u−1) b₂].

The two functions are zero at the boundaries. They model a curvature and an asymmetry without a specified rupture date. The prior standard deviation of the corrections, centered at zero, amounts to s = max(1 kg/s,
|q₁−q₀| / (3) and 2s respectively. Two Gauss-Newton iterations to
Start from zero, Jacobian by forward differences before 1 kg/s, then a propagation with the corrected coefficients. The measured residuals are the current flow rates q0 and q81 at 0.2 kg/s, and the pressure variations p40, p81 and p121 at 500 Pa if available and retained at both times. The pressure variations reduce the influence of a permanent mesh shift. No difference between target and prediction is used for correction.

Without pressures, maintain upstream pressure and correct withdrawal based solely on available flow meters. Suspend restoration after 1 440 if no pressure anchoring is provided. Without flow rates, maintain the last recorded withdrawal for internal propagation but publish no estimates. These internal states persist after breaks and may degrade subsequent estimates. An initial or other mask is rejected.

The ratio provides the determinant of the normal matrix of the sole observations divided by the square of its trace. A result close to zero signals poor separation between the two modes. Regularization yields a conditional result even in this case. The linearized uncertainty uses the last Jacobian, the inverse of the regularized normal matrix, and the prior floors of 2 500 Pa and 0.75 kg/s. It does not propagate the full covariance of the initial state and imposed conditions. Each output remains labeled as uncertain.

## Criteria and notation are unique

Reuse the [frozen thresholds](protocol.json) from the window on the six targets. Compare the MAE under strict anteriority to the 56 common dates. On the 58 restorations, check the maximum values of 5 000 Pa and 0.5 kg/s, the minimal coverage of 90 %, the rejections 25 and 49, the age of pressures, and the exact detection of bias. The gain in flow also requires a MAE strictly below that of the protected window for each of the three sections during each of the two ramps. Only the evaluator knows the ramp segmentation from the [counter-test](conditional.en.md). Each group contains only three dates. Neither an improvement nor a success at the thresholds qualifies the field measurements.
