# D02 · Offline estimation on a passive meshed network

## When two meters stop transmitting

The [pressure-based reconstruction](../validation/estimation54/README.md) is an option of the instant solver on a passive meshed network. It replaces each unknown injection with a measured pressure at the same node and also requires a current pressure at the reference. The solver builds a forest where each tree has a root at a prescribed pressure. The pipe flows satisfy the square of pressure differences and mass conservation at all other nodes. At the roots, the algebraic sum of flows yields the injections to be reconstructed.

The `MeshEstimator::estimate_with_pressure_recovery` method distinguishes reconstructed injections from measurements and preserves the loss indication. The other manometers serve as checks. A conflict rejects the reconstruction. Without redundant pressure, no independent check is possible. Input perturbations encode local sensitivity, without guarantee of operational coverage.

## Reference estimation

The `gazflow_study::state_estimation::mesh` module extends the [single-pipe reconstruction](12-offline-estimation.md). It uses a GazFlow `Network`, a fixed `MeshModel` configuration, `EstimationOptions`, and the observations already received in the [replay D01](../../testing/replay-d01.md). The [loop acceptance test](../../testing/estimation-d02-mesh.md) and the [coupled-loop benchmark](../../testing/estimation-d02-multiloop.md) mask two pressures and all pipe flows. The [Rust code](../../../back/crates/gazflow-study/src/state_estimation/mesh.rs) returns a state or a rejection diagnosis at each instant.

## Domain and observability

The active network is horizontal, connected, composed of passive pipes. It may be tree-like or contain multiple loops sharing pipes. Each pipe receives a known positive coefficient `K` in Pa²/(kg/s)². Diameters and lengths describe the test topology; the module does not derive `K` from geometry. The status of pipes remains fixed throughout the entire replay, including the historical window. A topology change requires separating periods and restarting the history.

For each node, exactly one external injection role is declared. The reference node balances the network. At other nodes, injection is either zero by construction or measured in kg/s, positive if gas enters. Absolute pressure instruments constitute a distinct register. The module verifies the declared position of each sensor and its canonical unit. Mixing nodes without withdrawal must be explicitly identified. An unknown injection never becomes an implicit zero.

Conservation fixes the flow rates in a tree. For a connected network with N nodes and M pipes, it leaves M − N + 1 free circulation variables. The loss laws fix these circulations together. The square of pressure remains then defined up to an additive constant. A single absolute pressure measurement at a point is sufficient to identify this constant in the exact model. The time-stepping method can extrapolate this constant via the reference pressure if the last anchoring point is sufficiently recent. This extrapolation is signaled. A missing injection measurement blocks both methods, even if other inverse methods could exploit pressure redundancy. The module infers no missing injection.

A pipe out of service is removed prior to tree construction. If an island is disconnected from the reference node, tree construction fails by citing a node in the island. Active components and altitude variations remain excluded. These restrictions define the method and do not constitute a general analysis of the network rank when instrumented.

## Flow and pressure calculation

For an oriented pipe from `i` to `j`, the law is `p_i² − p_j² = K q |q|`. At each node, the sum of outgoing flows minus incoming flows equals the external injection. Pressures are absolute in Pa. Signed flows follow the network orientation.

### Build the circulations

A width-first traversal from the reference yields a spanning tree. The calculation proceeds upstream from the leaves to the root to obtain a particular flow rate `q₀`, setting flow rates in pipes outside the tree to zero. Each such pipe closes a loop with the return path in the tree. The vector `cⱼ` takes the value +1 or −1 along this path according to the traversal direction and zero elsewhere. The code stores only nonzero coefficients. Pipes are sorted by identifier prior to the traversal.

These vectors preserve node balances and are independent, since each loop has its own pipe outside the tree. Any balanced flow is expressed as `q = q₀ + Σⱼ xⱼ cⱼ`. The passive model reduces to minimizing a strictly convex and coercive potential.

```text
Φ(q) = Σᵢ Kᵢ |qᵢ|³ / 3
∂Φ/∂xⱼ = Σᵢ cⱼᵢ Kᵢ qᵢ |qᵢ| = 0 à l’équilibre.
```

The derivative is the oriented sum of squared pressure losses within the loop. The unique minimum yields the model flows. The positivity of pressures after anchoring remains to be controlled. See the passive formulation in [Singh and Kekatos, § IV.A, equation 7](https://arxiv.org/pdf/1906.01711#page=4). GazFlow minimizes here along successive circulations, without relaxing the pressure loss equations.

### Close all loops at the same state.

To modify circulation j of `δ`, replace q with `q + δ cⱼ`. The derivative in this direction is strictly increasing in δ. At `−max |qᵢ|` and `+max |qᵢ|`, computed on the loop, all oriented terms are respectively non-positive or zero and non-negative or zero. A dichotomy of at most 64 iterations locates the root, including if the flow reverses direction. No calculation divides by flow rate.

If two loops share a pipe, adjusting the second loop may reopen the balance of the first. Therefore, after each traversal over all loops, the balance is checked **simultaneously** for each loop j.

```text
|Σᵢ cⱼᵢ Kᵢ qᵢ |qᵢ|| ≤ 64 ε max(1 Pa², Σᵢ |cⱼᵢ| Kᵢ qᵢ²)
```

Here ε = 2⁻⁵² in double precision. This numerical tolerance depends on loop losses, with a lower bound for nearly zero losses. Each iteration costs at most 64 evaluations per loop term, plus control checks. Highly coupled loops may converge slowly. After 256 iterations without loop closure, the calculation rejects the state with `InvalidHydraulicState`. This rejection also applies to sensitivity solutions. It does not imply any physical impossibility.

The [distribution tests](../../../back/crates/gazflow-study/tests/mesh_estimation.rs) control the sharing between two parallel pipes, the removal of one of them, and rejection when two low-resistance branches are coupled by a highly resistive branch.

### Anchor pressures

Following the tree, `Δ_i = p_ref² − p_i²` is computed. Each usable sensor provides a reference estimate `sqrt(p_mes² + Δ_i)`. The reference pressure is adjusted by the Huber function from module D02, and possibly further by its local causal regression. The reconstructed pressures amount to `sqrt(p_ref² − Δ_i)`.

The result provides the balancing flow, node pressures, active pipe flows, and maximum nodal and pipe law balance residuals. The acceptance test thresholds control these residuals on the benchmark. A non-positive or non-finite reconstructed pressure leads to the rejection of the entire state.

## Quality and uncertainty

The replay applies revisions according to their receipt date. The window includes only dates where a pressure and all measured injections coexist. Invalid, missing, or aggregated values are excluded. A pressure uncertainty of zero is also excluded, as is a measured injection without declared standard deviation: it appears in `excluded_sensors` and the instant is rejected with `FlowMissing`, rather than canceling its contribution to the interval. In pressure-constrained reconstruction, such an injection is treated as unobserved. Suspect sensors receive a tripled standard deviation. The list `excluded_sensors` refers to the current instant. The age refers to the last computable anchoring point.

For each measured injection, two solves with opposing perturbations of one standard deviation give changes in flow and in the drop in squared pressure. The largest magnitudes are summed across sensors. For transformation `p' = sqrt(p² ± Δ)`, the propagated scale is `(p σ_p + σ_Δ/2)/p'`. The robust reference uses the D02 settings, with a Huber parameter of 1.5 and a discrepancy threshold of four combined standard deviations. A discrepancy widens the interval and remains visible in any window that uses it. The 4σ threshold is not adjusted for the number of comparisons. The probability of a false conflict alert in a window therefore rises with the number of anchors in it (see the [single-pipe case](12-offline-estimation.md#observability-and-estimation)). The window regression adjusts the mean squared residual by `n/(n − 2)`. On the single-loop acceptance test, the average window half-width accordingly rises from 1 305.965 to 1 312.604 Pa (+0.51 %) and the maximum rises from 2 580.927 to 2 591.176 Pa (+0.40 %). On the [dynamic D02 series](../validation/series/d02-dynamic/README.md), the median increase per frame is +0.8 % and reaches +8.4 % on one frame, since the factor is larger when the window has few anchors. Seven frames in that series receive the `wide_interval` diagnostic. Errors, rejections, coverage and verdicts stay the same. Age adds a configurable linear scale.

These local sensitivities and nominal half-widths of 1.96 times the scale are neither rigorous bounds nor calibrated covariances. They are highly conservative. Amplitudes per sensor are summed rather than combined in quadrature. The scale of an anchor remains a weighted average of the σ values from sensors and does not decrease with the number of sensors. A coverage of at least 90% is a one-sided criterion. It excludes overly narrow intervals but does not detect overly wide intervals; it does not validate their width. For the [reconstruction of multiple injections](../validation/estimation54/README.md), the average half-width is approximately ten times the average error: 0.204 kg/s for 0.020 kg/s, and 163.8 Pa for 9.4 Pa. Uncertainties on coefficients, model, and topology are not estimated. Offsets are assumed corrected prior to replay if an independent calibration exists. The acceptance test leaves the injected bias uncorrected to observe robust behavior. No calibration of pipes or sensors is learned during this estimation.

The calculation does not model inventory variations, thermal or quality dynamics, or station setpoints. Equipment operating bounds are not evaluated. The validation is limited to an offline synthetic study.
