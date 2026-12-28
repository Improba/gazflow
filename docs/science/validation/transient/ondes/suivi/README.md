# Tracking the closure front within a cell

**Experimental result.** The sixteen trajectories from the [shifted protocol](../protocole.en.md) and the numerical checks for the [six R03 cases](../../r03-web/README.md) meet the existing thresholds. The first pair in frictionless series A yields error ratios of 0.415 for pressure and 0.414 for flow. The [first test](../README.md) remains rejected at 0.762 and 0.728. This experiment uses a numerical method distinct from TR-BDF2 with Euler restarts. The [web acceptance test for the integrated method](commande.md#verify-the-interface-and-the-six-exports) is checked separately. All six R03 cases still violate the downstream physical bound.

## Reproduction and verification

From this directory, using Python 3.10 or later and the adjacent directories in the repository, run

```sh
python3 -B -m unittest -v test_suivi
python3 -B mesurer.py
```

[mesurer.py](mesurer.py) loads the [historical shifted benchmark](../experiment.py) with the [transport.py](transport.py) module from this directory. The program verifies the identity of the tested class. It reuses the contract, the two references, and the R03 refinement criteria. The [JSON report](mesures.json) contains the maxima, dates, and potential rejections. Code 0 if all checks pass. A shifted divergence yields code 1. A data or R03 control anomaly interrupts execution with a diagnostic. No navigation archive or third-party dependency.

To verify a transport, call `mesurer.screen(solver=calcul)`. The function `calcul(config, n, dt, threshold)` returns the action date or `None` and the chronological list of `transport.Step` values. Instantaneous flows are in kg/s and integrated flows in kg. The states of the two prefixes are compared by value. The solver computes the control from its own downstream pressure. The references serve only for evaluation.

## Discretization

We retain the cells, time steps, face integrals, friction, and minmod reconstruction from the [initial prototype](../README.md). Two modifications occur.

1. Upon effective closure, place a marker at the inlet. Transport cΔt/Δx in cell units along the unfolded path of length 2N. The first half follows R downstream, the second follows L upstream. At boundaries, the reflected family provides the adjacent exterior value. The marker carries neither amplitude nor reference state.
2. Read the two traces at the left temporal boundary. If exact equality is achieved with a face or a cut, R takes the right spatial value and L takes the left spatial value. Upon detecting a crossing in a time step, the open state is published. This action applies to the next transport step.

In the cell being crossed, let m be the mean of the invariant, a and b its neighboring means, and w the fraction of width to the left of the marker. If 0 < w < 1 and m is strictly between a and b, reconstruct two plates.

    J = sign(b − a) min(|m − a|/(1 − w), |b − m|/w)
    gauche = m − (1 − w) J
    droite = m + w J

Their weighted average equals exactly m, and their values remain between the neighboring values. A jump separating two constant regions is reproduced exactly if only the mean of this cell and its neighbors are involved. In all other cells, at extrema and on entire faces, the initial reconstruction is retained. Face integrals are split at the cut. No new time step, no new cell. Each face shares a single integrated mass flow.

## Observations

The table gives the maximum of spatial average pressure errors at 8, 12, and 16 s, in Pa. The first two lines compare against the exact acoustic projection. The last two lines compare against the double mesh, which is unavailable beyond 256 cells.

| Series | 32 | 64 | 128 | 256 |
| --- | ---: | ---: | ---: | ---: |
| A without friction | 4.702 | 1.950 | 0.815 | 0.336 |
| B without friction | 4.623 | 1.907 | 0.783 | 0.326 |
| Pipe A with friction | 3.397 | 1.361 | 0.567 | n.d. |
| Pipe B with friction | 3.346 | 1.342 | 0.545 | n.d. |

* The largest ratio, combining pressure and flow, is 0.41964 for a limit of 1/√2. The relative mass deficit per time step remains below 2.42 × 10⁻¹⁶. Individual turbulent decay tests remain satisfied. With friction, the field self-convergence does not detect a common bias across meshes.
* At 256 cells without friction, the maximum downstream peak after 8 s is 9.78 Pa for A and 9.76 Pa for B. This descriptive maximum depends on the chosen trace. The first tracking trial preserved the upstream spatial convention. It yielded 1,000 Pa of error when the time step exactly coincided with the jump, reading the other side. The protocol-prescribed left temporal boundary corrects this reading without altering the integrated flow.
* R03 retrieves the three closure decisions at 6.75, 6.6875 and 6.65625 and maintains the three holds. The largest refinement ratio is 0.50672 for a limit of 0.6. At all time steps, the maximum absolute deviations of 5.858 Pa, 0.000051 kg/s and 1.197 × 10⁻⁶ kg are observed against the dissipative reference. Against the acoustic limit, values of 5.905 Pa, 0.000714 kg/s and 0.000985 kg are reached. Pressure maxima occur at restart at half-step, on 64 cells. The left-time trace drops into the reconstructed extreme cell with constant value. The relative mass defect per time step remains below 2.35 × 10⁻¹⁶. Upstream flow rate and linepack derivative are both zero at the computed precision.

## Usage conditions and rejection criteria

The studied domain is a single horizontal isothermal pipe with uniform cross-section, perfect gas with constant speed of sound, and no convection. Initial rest condition, outlet closed from the origin, upstream setpoint piecewise linear, with at most one upstream closure. [Local tests](test_suivi.py) verify both jump orientations, positions near a face, extrema, traces, and rejections prior to mutation in case of reopening, internal slope break at open step, zero step, retrograde or covering a full traversal.

**Counterexample outside domain.** Artificially initialize R to ±154 Pa and L to zero in the first 32 cells, then close both ends simultaneously without friction. The upstream jump is tracked, but the downstream jump is diffused and numerically reflected before its physical return. The maximum error on R near the inlet up to 4 s reaches respectively 59.78, 54.14, and 51.13 Pa at Courant numbers 0.25, 1.375, and 2.25. Local conservation and accuracy around the tracked front thus do not guarantee the correctness of the field for multiple jumps.

A transport module must declare a distinct integrator, reject configurations outside the domain, save the marker position with the averages of the two invariants, and preserve integrated flows at ports. Reconstructing the flow via trapezoidal interpolation of instantaneous traces would introduce up to 6.06 × 10⁻⁶ kg of error per R03 step. The production control must compare actual results emitted by the service against references and distinguish the integrator in origin, without announcing a fictitious Euler restart.

The [Rust module and its command](commande.md) allow rerunning the calculation. It does not provide session recovery during propagation.
