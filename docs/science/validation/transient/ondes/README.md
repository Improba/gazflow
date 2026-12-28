# Delayed and reflected waves in an isolated pipe

**Negative result on the coarse mesh.** The error report between 32 and 64 cells exceeds the predefined threshold for pressure and flow rate in the frictionless series A. Errors decrease, but too slowly to satisfy the [protocol](protocole.en.md). Mass conservation therefore does not guarantee front accuracy.

This autonomous Python prototype tests characteristic-based transport using finite volume method. The experiment differs from R03. It enforces closure, runs the calculation until 16 s, and uses a different integration scheme than the TR-BDF2 box with Euler restarts. It modifies no GazFlow criteria.

## Reproduction

Since this document, Python 3.10 or later, standard library only.

```sh
python3 -B -m unittest -v test_experiment
python3 -B experiment.py
```

Six unit tests must pass. The second command prints the complete JSON report and returns **1** in case of experimental failure, **0** if all criteria are satisfied. The [archived report](mesures.json) contains two failures and corresponds to code **1**. The calculation performs a protocol fingerprint check before starting. Values rounded to the nearest decimal depend on the mathematical library.

## Calculation and verification

[transport.py](transport.py) stores the averages of the invariants R, L = p − p₀ ± cq/A. For each family, the minmod slope takes the smallest absolute value of the differences of neighboring cells with the same sign, zero otherwise, and at the boundaries. At each face, the affine reconstruction is integrated from the characteristic foot over a distance cΔt. A wall reflects the incident wave identically. At imposed pressure, R = 2(p_source − p₀) − L is integrated taking into account the passage time. No complete conduit traversal is allowed per time step.

The difference between the two integrals in cell units, multiplied by AΔx/(2c²), yields a directed mass shared between neighboring cells. The linepack is recomputed by summing average pressures. Instantaneous flow rates and port pressures are distinct interpolated traces from the integrated flows. Friction governs transport through two local half-steps at constant pressure. The flow rate decreases exponentially at the predicted rate at mid-step. The Darcy law connects the laminar branch to Nikuradse's regime via a quintic polynomial between Reynolds numbers 2 000 and 4 000, using Lee, Gonzalez, and Eakin viscosity data for methane.

[experiment.py](experiment.py) separately constructs the reference without friction. At rest before time zero, the first emission U(t) equals twice the upstream pressure deviation until closure f. It then becomes zero until 8 s, as the first return has not yet occurred. The two closed walls reflect the wave without sign change, so U repeats with a period of 8 s. For ξ = x/c in seconds,

    R(x,t) = U(t − ξ)
    L(x,t) = U(t − 8 + ξ)
    p − p₀ = (R + L)/2
    q = A(R − L)/(2c)

The exact integral of the ramp and plateau yields the average of each cell, even across a discontinuity. The test verifies the invariance of this projection after grouping two cells and its consistency with isolated mass. With friction, only the spatially uniform turbulent decay is confronted with an analytical solution. The full problem with friction is compared to the double mesh, which would not detect a common bias.

## Results

Each value is the largest spatial average error at the three observations of 8, 12, and 16 s. Frictionless series use the analytical solution. With friction, each column compares the indicated mesh to the double mesh. The 256-cell mesh is the last available.

| Series | Field | 32 | 64 | 128 | 256 |
| --- | --- | ---: | ---: | ---: | ---: |
| A without friction | p (Pa) | 21.031 | 16.036 | 9.729 | 5.622 |
| A without friction | q (kg/s) | 0.02803 | 0.02040 | 0.01210 | 0.00701 |
| B without friction | p (Pa) | 25.887 | 16.082 | 9.689 | 5.603 |
| B without friction | q (kg/s) | 0.03455 | 0.02045 | 0.01207 | 0.00699 |
| Pipe A with friction | p (Pa) | 10.501 | 6.531 | 4.186 | n.d. |
| Pipe A with friction | q (kg/s) | 0.01376 | 0.00845 | 0.00515 | n.d. |
| Pipe B with friction | p (Pa) | 10.624 | 6.606 | 4.166 | n.d. |
| Pipe B with friction | q (kg/s) | 0.01420 | 0.00851 | 0.00513 | n.d. |

* The rejected ratios are 0.76250 and 0.72784 against 1/√2 ≈ 0.70711. The largest remaining ratio is 0.64089. The transition from A to B primarily affects the error of the 32-cell mesh. This result reveals sensitivity to the shift on the first pair of meshes and does not determine the asymptotic order.
* At 256 cells, the time step reaches exactly the jump at 10,6953125 s for A and 10,7421875 s for B. The peak downstream error after 8 s then reaches 500 Pa for each shift, which is half of the jump. The left-trace convention makes this value particularly sensitive to sampling. This descriptive maximum is distinct from the spatial average used for the verdict.
* All sixteen trajectories satisfy conservation checks. Maximum relative defects of 1.18 × 10⁻¹⁹ per cell, 2.42 × 10⁻¹⁶ per global step, and 1.64 × 10⁻¹⁶ at the final signed cumulative. Wall flows and inventory drift after closure are zero at the computed precision. The maximum deviation from the frictionless invariant bounds is 2.28 × 10⁻¹³ Pa.
* The isolated turbulent source preserves the sign, dissipates, and maintains pressure. For both orientations, its absolute error decreases from 1.07 × 10⁻⁹ to 1.67 × 10⁻¹¹ kg/s between 16 and 128 stages.

These tests do not cover convection, coupled junctions, a real equation of state, measured turbulence, or an automated decision chain. They do not justify replacing the integrator in the engine.

The [closure front tracking](suivi/README.md) follows the same criteria. The results from the above first test are preserved.
