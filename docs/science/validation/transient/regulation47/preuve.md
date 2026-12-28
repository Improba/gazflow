# Enclosure with reflections and a valve with finite travel

## Equations and causality

We restart the [variable change from campaign 46](../regulation46/preuve.md). The coordinates are u = t − s and v = t + s, where s measures the travel time from the tank. We denote y as the mass loss of the tank since the start, d as the excess demand over 3 kg/s, K = 200 λ √π, and C = K/2. The initial profile is subtracted from both invariants.

~~~
P₀² = 2 812,5² + 9 K (v−u)
q = 3 + (r+l)/2                  P = p/1600 = P₀ + (r−l)/2
r_u = l_v = g = C (9/P₀ − q|q|/P)

cuve    u = v = t                l = r + y/2
                                 y' = d − r − y/4
vanne   v = u + 8 = t + 4        r = V − l
~~~

V equals twice the excess flow over the initial 3 kg/s. For a course of duration T, each order at time a adds to V the ramp ±(4/T) min(T, max(0, t−a)), with alternating signs starting from +. The [calculation](service.py) checks the end of each course before the next order. It verifies P < 3 000 at the valve, i.e., p < 4.8 MPa. The critical flow law from the [protocol](../regulation42/criteres.en.md) remains therefore applicable. The quantity V is continuous, even at the start of a course.

For u ≤ 0 and v ≤ 4 the operating mode remains unchanged. The calculation starts from these initial zero values of r and l, then proceeds with v increasing, and for each v, u increasing. It stops at t = 16, i.e., u+v = 32. The last value of v is 20 at the valve. Squares of side h = 1/n are divided into triangles at both edges. For a given v, the valve reads only the controls up to v − 4, already computed along the tank diagonal. The program fails if an order remains uncertain for a sufficiently long time to invalidate this shift. More precisely, after column j, if the pending hook starts at node i, then j−i < 4n must hold. The next valve time (j+1)/n − 4 thus does not exceed i/n. Even in case of equality, the next ramp still contributes for zero. This progression includes the reflections of the initial disturbance and the rebound. It imposes no historical date on the valve.

On each control interval, the integration of the two invariants along their characteristics and that of y yields locally a unique solution. Indeed, near a boundary, the incident value is substituted into the outgoing data. There are no reflections on a time band shorter than four seconds. The differences of the integrals are thus bounded by a Lipschitz constant multiplied by the duration of the band and by the maximum difference of the functions. Taking a sufficiently short band ensures contraction. The process continues as long as the values remain within a bounded domain with P strictly positive. The changes in slope of V and the jump in d yield continuous, piecewise Lipschitz functions, whose derivatives used below exist almost everywhere. The hysteresis thresholds are treated in the order of their appearance.

## Slopes over an entire cell

To compute a quadrature with controlled error despite slope discontinuities, the transverse derivatives R = r_v and L = l_u are also transported. We have R_u = g_v, L_v = g_u. On the diagonals, derivation along the boundary gives

~~~
cuve     L = R + y'/2
vanne    R = V' − L − 2g
~~~

R enters through the side with u constant, L through the side with v constant. A missing input on a triangle is provided by the diagonal. The incoming derivatives are intervals over the entire side. The slopes of V are expanded to the envelope of the two possible slopes for any step that could contain an edge of a ramp.

The bounds are verified cell by cell. Here is the detail of the continuation reasoning. Start from strict assumptions
|g|, |g_u|, |g_v| < 1 and |R|, |L|, |y'| < 15.

1. Expand the incoming transverse slopes by h. At the tank, evaluate y' with r expanded by 16h from the lower corner and y expanded by 15h. Verify |y'| < 15 and bound L from the diagonal, with an expansion of h. At the valve, bound R from V' − L with an expansion of 2+h. Verify |R| and |L| < 15.
2. Starting from the lower corner, add to r the intervals [0,h]R then [−h,h], and to l the intervals [0,h]L then [−h,h]. The two-segment path remains within the cell by taking the correct order, including on triangles. The two extreme values of v−u bracket P₀. Evaluate q, P and g on these intervals. Check that P > 2 700 and |g| < 1. Tighten the boundary slopes using this interval of g. At the tank, use [0,h]g for the contribution of r_u and [0,h]y' for y.
3. Compute g_u and g_v and verify that their modules remain strictly less than 1. With a = C |q|/P and b = a q/P, the formulas are valid even at q = 0, since (q|q|)' = 2|q|.

~~~
g_r = b/2 − a               g_l = −a − b/2
g_P₀ = b − 9 C/P₀²          H = 9 C/P₀
g_u = g_r g + g_l L − g_P₀ H
g_v = g_r R + g_l g + g_P₀ H
~~~

These strict inequalities exclude a first exit from the assumed bounds as we progress in time within the cell. At discontinuities of slope, the same argument applies on both sides, including all incoming traces and possible boundary slopes. It applies to derivatives along trajectories where they are transported, R at fixed v and L at fixed u. For outgoing sides, add h g_v to R and h g_u to L. From the diagonal, use [0,h] instead of h because path lengths vary. Only internal sides within the domain are used thereafter.

## Integration and node transition

If f is absolutely continuous with f' in [a,b] almost everywhere, the trapezoidal error is the integral of (h/2−x)f'(x) over [0,h]. Its absolute value is at most (b−a) h²/8. This bound applies to g in each direction, then to y' on the diagonal with y'' = −g − R − y'/4. The fold lands on a node. We take the d of the considered segment, without integrating across its jump.

A first enclosure of each invariant increment is h g(departure) + h² [a,b]/2 by integration of the remainder. It is used to evaluate g at the end of the step, with the boundary condition if necessary. For y, at both prediction and correction, we solve

~~~
(1+h/8)y₁ = (1−h/8)y₀ + hd − h(r₀+r₁)/2 + erreur du trapèze.
~~~

The corrected values are used to reevaluate the source for the next step. The operations are performed on the full endpoints in units of 10⁻¹². Quotients round outward. The profile and enclosure of √π are those from the [campaign 46](../regulation46/contact.py).

On each segment, y₀ + [0,h]y' bounds all pressure drops and 3 + d − y' bounds all inflow rates. The inventory control requires −750 < y < 12. It is necessary that q < 10 at injection and 3 + d + max(0,−q) < 10 at withdrawal. With these strict inequalities, the tank balance satisfies the entire demand. The inflow rate q = 3 + r + y/4 to the tank is continuous, even at the reversal. Thus, the flow bounds obtained almost everywhere on each segment also hold at both ends of the segment, with the unilateral demand values controlled at the reversal. For a minimum, the lower bounds on segments provide a lower bound and the upper bounds at nodes provide an upper bound.

As soon as a segment can contain the active threshold, the sign of y' must prove monotonic traversal until the first node on the other side is certainly reached. No return is then possible on this group of segments. A group crossing the reversal is rejected. Over its duration Δ, we extend the chords between lower endpoints and between upper endpoints by Δ² sup|y''|/8. Their intersections with the threshold bound the order. We reverse the sign of y and the threshold to handle a descent.

## Analytical reference case without friction

At K zero, the round-trip path yields exactly r(t,t) = V(t−4) − r(t−8,t−8) − y(t−8)/2, with zero signals for t < 0. Let G denote the causal convolution with exp(−t/4). Until 16 s inclusive,

~~~
y = G[d − V(t−4) + V(t−12)] + G²[d(t−8) − V(t−12)]/2.
~~~

For the unit step and the positive ramp t, G gives B = 4(1−exp(−t/4)) and J = 4(t−B), respectively. G² gives C₂ = 4(B−t exp(−t/4)) and J₂ = 4(J−C₂). All these functions are zero at negative times. The [test](test_service.py) for B solves for the three thresholds by decimal bisection and then compares the 320 mass losses at the nodes of the grid with resolution parameter 20. This independent numerical reference checks the signs and reflections. The proof with friction relies on the intervals above.
