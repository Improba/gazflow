# First contact before the valve return

The bounding refers to the isothermal equations without convection from the [historical protocol](../regulation42/criteres.en.md), with exact decimal data and continuous threshold readings. We do not assume that observed errors decrease to a given order.

## Dependency domain

Set s = (1 600 − x)/400, in seconds from the vessel, Z = 1 600, P = p/Z, K = 200 λ √π and P₀ = √(2 812.5² + 18 K s). The initial flow is 3 kg/s. Subtracting this steady state from the two pipe invariants gives

* r = q − 3 + P − P₀, directed toward the tank,
* l = q − 3 − P + P₀, directed toward the valve,
* y = 11 250 − M, inventory loss in kg.

We fictitiously extend the free end and the upstream boundary to the initial flow rate. With u = t − s and v = t + s, the disturbance lies within the triangle 0 ≤ u ≤ v ≤ 6. At u = 0, the wave emanating from the tank starts with zero amplitude. The incident invariant r(0,v) is zero, since the region outside the cone remains in the steady state. Within the triangle,

~~~
∂u r = ∂v l = g = (K/2) (9/P₀ − q²/P)
q = 3 + (r+l)/2                 P = P₀ + (r−l)/2
P₀² = 2 812,5² + 9 K (v−u)
l(t,t) = r(t,t) + y(t)/2       y(0) = 0
y'(t) = d − r(t,t) − y(t)/4    d = pointe − 3
~~~

In the [Rust benchmark](../../../../../back/crates/gazflow-core/tests/regulation42.rs), the Darcy term for an invariant is −λ c² q |q|/(2 D A p) per second. Since p = Z P, its coefficient becomes K = λ c²/(2 D A Z) = 200 λ √π, i.e., 4 √π for A and 6 √π for B. The initial profile satisfies d(P₀²)/ds = λ c × 9/D = 18 K. The change of coordinates yields d/dt = 2 ∂u along the path toward the tank and d/dt = 2 ∂v on the other path. We thus divide the Darcy term by two to compute g. The positivity of q is verified below. The diagonal condition arises from P = M/4 at the junction. Integrating r from u = 0, l from v = u, and y from zero yields a Volterra integral system. The terms are smooth for P and q positive. We first substitute the integral of r into the diagonal data. Over a sufficiently short time interval, each difference between two iterations is bounded by the duration of the interval multiplied by a Lipschitz constant and the uniform norm of the previous difference. The bounds below allow solution extension. Derivatives are taken from the perturbed side of the front.

The pipe has a four-second travel time. The front originating from the initial withdrawal cannot complete a round trip before 8 s. Before first order, the valve remains critical at a flow rate of 3 kg/s, as the pressure at the inlet remains that of the initial regime (less than 4.8 MPa) until 4 s in the absence of control. The first order occurs before 4 s. It cannot modify the tank before its date plus 4 s. We verify **after** bounding that the contact occurs prior to these two influences. We use only this part of the extended solution for the decision.

## Uniform bounds on derivatives

By continuity, consider the limits −1 ≤ r ≤ 0.11, −2 ≤ l ≤ 9 and 0 ≤ y ≤ 17. Then 1.5 ≤ q ≤ 7.56 and P ≥ 2 800, since |P − P₀| ≤ 5 and 2 812.5 ≤ P₀ ≤ 2 820. With K ≤ 10.8,

~~~
−0,1 < −5,4 × (7,56² / 2 800 − 9 / 2 820) ≤ g
g ≤ 5,4 × 9 / 2 800 < 0,018.
~~~

Integrating over at most six seconds of coordinate, we obtain −0.6 ≤ r ≤ 0.108. For 4 ≤ d ≤ 4.5, y remains positive after departure, since y' > 0 at y = 0. Moreover,

~~~
y ≤ 4 × 5,1 × (1 − exp(−6/4)) < 16,32.
~~~

Integrating l from the diagonal, we obtain −1.2 ≤ l ≤ 0.108 + 17/2 + 0.108 < 9. These inequalities close the continuity argument. Before contact, the flow rate to the tank is 3 + r + y/4, strictly between 0 and 10 kg/s, and peaks remain below 10 kg/s. For y ≤ 12, y' ≥ 0.89 kg/s. Levels 5 and 12 thus each have a unique first passage, without possibility of return below this level during the extended peak.

Here are the upper bounds used for the remaining quadrature. For each coordinate u or v, the first two derivatives of P₀ are bounded in absolute value by 0.02 and then 10⁻⁶. Treating g as a function of (r,l,P₀), each first derivative is bounded by 0.016 and each second derivative by 0.002. Indeed, for q²/P, the derivatives of q are at most 1/2, and those of P at most 1, and these two forms are affine. The following bounds include the term 9/P₀ and use q ≤ 8.

~~~
5,4 × (8/2800 + (64 + 9)/2800²) < 0,016
5,4 × (0,5/2800 + 16/2800² + 2(64 + 9)/2800³) < 0,002
~~~

For z = u or v, let Lz be the sum of the absolute values of the first derivatives of (r,l,P₀) with respect to z, and Hz the same sum for the second derivatives. Then |g_z| ≤ 0.016 Lz and |g_zz| ≤ 0.002 Lz² + 0.016 Hz. The following upper bounds are verified by continuity, by substituting each proposed bound into its integral over a length at most 6.

1. r_u and l_v equal g. For |r_v| ≤ 0.02, the integral of g_v from u = 0 has absolute value at most 6 × 0.016 × (0.02 + 0.1 + 0.02) < 0.02. Therefore |g_v| ≤ 0.0025.
2. On the diagonal, l_u = r_v + y'/2, with |y'| ≤ 5.1. The bound |l_u| ≤ 3 is closed by 0.02 + 5.1/2 + 6 × 0.016 × (3 + 0.1 + 0.02) < 3. Therefore |g_u| ≤ 0.05. We have
   |y''| ≤ 0.1 + 0.02 + 5.1/4 < 1.4.
3. For |r_vv| ≤ 0.002, we have Lv ≤ 0.14 and Hv ≤ 0.004501 since l_vv = g_v. Then |g_vv| ≤ 0.0002, and its integral is at most 0.0012 < 0.002.
4. On the diagonal, l_uu = g_v + r_vv + y''/2 − g_u. Its absolute value is at most 0.7545. For |l_uu| ≤ 1, Lu ≤ 3.12 and Hu ≤ 1.050001 since r_uu = g_u. Therefore |g_uu| ≤ 0.04 and 0.7545 + 6 × 0.04 < 1.
5. Finally, y''' = −g_u − 2 g_v − r_vv − y''/4 on the diagonal, so |y'''| ≤ 0.5.

## Arithmetic and threshold crossing

The [calculation](contact.py) works in units of 10⁻¹², with arbitrarily sized integers. Each division is separately rounded down and up. The integer square root provides the lower bound of the profile, and the lower bound incremented by one gives an upper bound. The [tests](test_contact.py) verify the enclosure of √π by Machin's formula and the alternating remainders of two arctangents.

At each node, an extended Euler predictor of h² sup|g_z|/2 bounds the terminal value for each of the two directions. g is then evaluated in intervals. The trapezoid is subsequently enlarged by h³ sup|g_zz|/12. On the diagonal, for each enclosure of r (prediction followed by correction), we solve

~~~
(1 + h/8) y₁ = (1 − h/8) y₀ + h d − h(r₀+r₁)/2 + erreur
|erreur| ≤ 0,5 h³/12.
~~~

We thus deduce l at the same vertex. The source is re-evaluated on the corrected values before any subsequent step. These enclosures propagate errors from previous vertices, without grid extrapolation.

Between the last vertex strictly below the level and the first certainly at or above the level, the chords between lower and upper bounds are enlarged by 1.4 Δt²/8. Their intersections with the level, restricted to the segment, yield the extreme times. The result is rounded outward only to the microsecond for the ratio.

## Local effect of the fold

At the planned fold, the loss exceeds 11 kg. After immediate reduction, d = 0 and y' = −r − y/4. Until the first possible influence of the valve, less than two seconds remain to be studied. The same bounds on amplitudes close by comparison with (11 + 0.44) exp(−2/4) − 0.44 > 2.4 as a lower bound for y, and y' < 0 as long as y > 2.4. The inventory thus rises over this interval. The slope break at the fold does not occur in any quadrature of the maintained peak. After arrival of the wave, this argument is no longer sufficient.
