# What the calculation bounds

## Measurement, replay, and travel time

We extend the [continuous benchmark](../regulation47/preuve.md), independent of the GazFlow solver. We retain its variables, its two boundary laws, and its interval-based calculations. The mass loss from the tank is y; the margin at minimum is 12 − y in kilograms. With d denoting the excess demand over 3 kg/s, and r and l the two invariants after subtracting the initial profile, the tank boundary conditions are

~~~
y' = d − r − y/4       l = r + y/2       q = 3 + d − y'.
~~~

The opening command responds to y crossing 5 on the way up. The return command responds to y crossing 3 on the way down. The regulator sees y(t − m), which is zero for t < m. With a fixed delay and continuous readings, crossings remain ordered and each produces a command m seconds later. Each crossing of the **new** trajectory must therefore be shifted. Adding m to the times from campaign 47 would already be wrong at the return command. The jump of d to zero falls on a time grid node at 5 + b for A or 4 + b for B, in seconds.

The first signal emitted by the valve takes 4 s to reach the tank. With the [40 subdivision enclosures](../regulation46/resultats.json), it arrives no earlier than 5.497306 + m for A and 5.300289 + m for B. If the peak is maintained, y reaches 12 at most by 5.411279 and 4.309231 s respectively. The return journey from the tank via the valve takes 8 s. Thus, until the first sustained peak contact, no command modification due to m ≥ 0 can affect the tank. A strict replay occurring strictly after the upper bound of the contact arrives too late for any m ≥ 0. The [calculation](retard.py) verifies that the intervals of early contacts overlap those of campaign 46 and publishes a more precise enclosure for these contacts in that campaign. The reverse would be false for a prolonged service.

## Command interrupted

The flow rate at the inlet is 3 + V/2, where V varies between 0 and 4. When all runs are disjoint, the full ramps of campaign 47 are applied. Otherwise, the only allowed overlap here is a recall interrupting the second opening. With the dates of the two last orders a and c and the run duration T, the position at recall corresponds to an ascent duration L = min(T, c − a). For t ≥ c,

~~~
V(t) = (4/T) max(0, L − (t − c)).
~~~

Before t, we keep the ascent with a ceiling at 4. We use the outer bounds of L and t − c. On a segment that may contain c, we combine the values from the two branches and the possible slopes. Beyond c + L, the slope is zero. The slope interval also includes zero if the end-of-run can occur within the segment. Here T equals 2 or 4, so the factor 4/T is an integer. An ambiguity in the order of thresholds, another interruption, or a non-critical regime stops the computation.

## Continuous control

The function `advance` reuses the cell-by-cell calculation from [campaign 47](../regulation47/service.py), with the same slope bounds and trapezoidal error bounds, the signed Darcy term, and rounded quotients outward in units of 10⁻¹². The mesh in u = t − s and v = t + s, where s measures the path from the tank, has a step size h = 1/n. We go up to v = H + 4 at the valve and u = v = H at the tank. The cells feeding these two boundaries up to horizon H are thus fully covered. A still uncertain crossing must occur within less than 4 s, so the valve calculation can use previously isolated crossings. The delay m ≥ 0 further increases this causal margin.

On a tank segment, we intersect the two estimates from the endpoints, y₀ + [0,h] y' and y₁ − [0,h] y', with the enlarged envelope of the two endpoints by h² sup|y''|/8. This latter bound comes from the affine interpolation error. It holds as well when y'' is bounded almost everywhere and y' is absolutely continuous on the segment. The demand jump occurs at one endpoint, and we take the interior derivative. The smallest lower margin over these segments and the smallest upper margin at the node bounds enclose the continuous minimum. Continuous control is required.

~~~
−750 < y < 12       q < 10       3 + d + max(0, −q) < 10.
~~~

In case of possible contact with the lower inventory limit, we mathematically extend the requested withdrawal until a strictly greater loss than 12 kg is reached or the test ends. This extension provides no delivery credit. Let a be the start of the first suspect segment and z the first node certainly beyond it. We verify that y(a) < 12 and that 0 < p ≤ y' ≤ P on [a,z]. With [l,u] bounding y(a), the first contact occurs in

~~~
[a + (12 − u)/P, min(z, a + (12 − l)/p)].
~~~

Indeed, the integrals of the two extreme slopes bound the growth from point a. The strict upper bound on p excludes a mere grazing contact. Without a certain overshoot, one could not conclude to impossibility. As for success, the sweep is completed up to the valve to verify boundary assumptions.

## Distinct control without friction

For B with m = b = 50 ms, the [test](test_retard.py) removes friction. The indices denote a temporal shift in seconds, the functions are zero before 0 and G is the causal convolution with exp(−t/4). At the connection, r = V₄ − r₈ − y₈/2 and y = G(d − r). Substituting up to 24 s inclusive, we obtain

~~~
y = G(d − V₄ + V₁₂ − V₂₀)
  + G²(d₈ − d₁₆ − V₁₂ + 2 V₂₀)/2
  + G³(d₁₆ − V₂₀)/4.
~~~

For x = max(t,0)/4, the image of the step under Gᵏ is Bₖ = 4ᵏ (1 − exp(−x) Σⱼ₌₀ᵏ⁻¹ xʲ/j!). The image of the ramp is Jₖ = 4(Jₖ₋₁ − Bₖ) with J₀ = 4x. The test isolates the four passages by decimal dichotomy, applies the delay, and verifies that the reference case runs are disjoint. It compares orders and the 480 mass losses obtained without discretizing the pipe against enclosures at 20 subdivisions. This numerical comparison verifies signs, delays, and reflections. The friction-included enclosure relies on interval-based calculations.
