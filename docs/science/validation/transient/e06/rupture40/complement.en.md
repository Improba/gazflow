> English translation. [Original evidence file](complement.md) preserved verbatim.

# R21 · Additional analysis after reviewing the frictionless case

Grid convergence does not quantify the bias after reflection. For side G, at τ = 2.5, compare the numerical profile to a hodograph solution over 1/4 ≤ x ≤ 1, outside the potentially disturbed domain near the lip. The initial exploratory calculation at the bottom indicates 0.77485 MPa.

Add on the same branched grids a variant with a constant Darcy factor of 0.010, the previous value from the [wall benchmark](../detente/paroi/README.md). Hydraulic diameters D on the main pipe and D/√2 on each of the circular branches with half the cross-section, without singular loss at the idealized separator. Preserve energy and account for the exact impulse of the source at each half-step on each segment. Maintain the balance controls, the four grids, the same time horizon, and the same rejections. In case of rejection, do not extend the solution using an improvised discharge law. Compare the differences between grids and their effect on pressures and mass losses. No adjustments to the N₂ delays. This sensitivity calculation excludes real gas and convection.
