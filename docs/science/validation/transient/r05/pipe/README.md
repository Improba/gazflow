# R05 · Reservoir and pipe with distributed accumulation

The [case without volume](../README.md) establishes the balance between a reservoir and a resistance. This benchmark retains a 1,000 m³ reservoir and replaces the resistance with a 10 km long pipe of 500 m³ capacity. Both inventory balances contribute to the holding time calculation. The [Rust example](../../../../../../back/crates/gazflow-study/examples/reservoir_pipe_r05.rs) couples existing public calculation inputs. It modifies neither the autonomous reservoir nor the HTTP service.

## Reference before computation

The [criteria and reference values](criteria.en.md) and the [analytical reference case](reference.py) precede numerical resolution. The independent reference checks the expected values during de-stocking, the counter-example, and the acoustic mode equations at connection.

The downstream demand reaches 5 kg/s and the external supply to the reservoir is 2 kg/s. In the pre-prepared discharge solution, the pipe provides 1 kg/s by drawing from its inventory. The reservoir thus transfers 4 kg/s and loses 2 kg/s net. Its threshold of 7 200 kg must be reached at **5 400 s**. The counterexample delivers the total supply to the reservoir while also preserving the variation of the pipe's inventory. It reports 3 600 s and loses 3 600 kg in the global balance at that instant. A third calculation maintains both inventories constant with an inflow of 5 kg/s.

A small wave superimposed on the discharge varies the transfer at the interface. Its initial flow profile, initial pressure, and natural frequency are defined by the exact boundary conditions. Only the initial profile enters the solver computation. The solution over the first 16 seconds is used to compare three discretizations for pressures, flows, and each of the two inventories.

## Solution of the connection

At each time step of duration h, the benchmark seeks the positive flow from the reservoir to the pipe. Starting from the same accepted physical state, it applies the following operations to each candidate flow.

1. `Reservoir::simulate` solves a phase with constant supply and transfer rates. Only the final reservoir pressure and the actually admitted masses are considered.
2. `transient::step_euler` solves the full profile using this upstream pressure and the imposed downstream withdrawal. The history contains flow rates, pressures, and volumetric masses at mesh points. The Euler implicit method integrates the flow of the step to its final value.
3. The interface defect is the flow rate computed by hydraulics minus the actual mass withdrawn from the reservoir divided by h. The false position method maintains the bracket between zero and the authorized capacity defined by the inventory and the terminal. The flow derived from the inventory is rounded up to the nearest floating point value so that the B07 contact test can include equality. The accepted mass remains bounded by B07. A demand not served exceeding 10⁻⁹ kg or an internal contact beyond 10⁻⁹ s of rounding is forbidden to accept the step.
4. The benchmark requires a flow rate deviation of at most 10⁻¹¹ kg/s over a maximum of sixteen evaluations. It checks flow rates at both ports, common pressure, and balances. Each time step starts from the previous state without re-running rejected tests. The absence of a root, a hydraulic error, or a threshold violation terminates the test.

The relative tolerance of Newton's method is set to 10⁻¹³ for this example. The continuity tolerance remains at 10⁻¹². The [balance criteria](criteria.en.md) are distinct from the solution tolerances. The parameters affect no other call. The contact restitution interval comes from B07. It does not measure an uncertainty on the pipe model.

## Independent checking and reproducibility

In the limited backend container, starting from `/app/back`, use a persistent empty output directory. These tests do not require any external corpus or IPOPT.

```bash
cargo test --locked -p gazflow-study --example reservoir_pipe_r05 -- --test-threads=1
cargo test --locked --release -p gazflow-study --example reservoir_pipe_r05 -- --test-threads=1
cargo run --locked --release -p gazflow-study --example reservoir_pipe_r05 > /out/pipe.json
```

The [Python reader](verify.py) uses only the standard library. It checks the fingerprints of the [criteria](criteria.en.md) and the reference case, the completeness of the seven time series, and each step. From the root of the repository, with the output files accessible at `/out`, run

```bash
D=docs/science/validation/transient/r05/pipe
python3 -B "$D/reference.py"
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/verify.py" /out/pipe.json > /out/summary.json
```

The raw JSON preserves the initial profile and every accepted profile. Flow rates in kg/s are directed from reservoir to load. Fields `injected_kg` and `transferred_kg` represent mass per time step. The reader reconstructs the mass of each cell by multiplying the average volumetric densities at the ends by its volume. Residuals are recalculated separately at each time step and from the initial state using the following conventions.

```text
réservoir    Δm − injecté + transféré
raccord      transféré − h q(0)
conduite     ΔM − h [q(0) − q(L)]
ensemble     Δm + ΔM − injecté + h q(L)
```

A change in profile, time, mass, contact tolerance, or flow can alter a balance or a decision. The [adversarial tests](test_verify.py) require rejection of such inconsistencies. The summary provides the maximum errors, refinement ratios, first contact, the balance of the counterexample, and cumulative masses.

## First run and regression check

The first pass successfully passed the three Rust tests. The first contact test then covered only the four-cell mesh. The trajectory export failed at the beginning of the last stockpiling step on eight cells, at 5 250 s, with a step size of 150 s. The message was `no admissible transfer over the whole interval`. The program therefore did not produce a fully exploitable family. The SHA-256 fingerprint of the log from this first run is `cb831ece6d3db671f182f9513cba68a1eb900bc52c4487781d679b58e671d0c5`.

The `terminal_bracket_survives_every_mesh_and_rejects_late_contact` test now checks the three linepack meshes. For each mesh, it displays the inventory levels of the two nodes just before the last time step, the maximum flow defect from previous steps, its signed integral, and the connection defect against the authorized maximum flow. It requires contact at the last time step and rejects a time step extended by one millisecond that would exceed the inventory limit.

The first version accepted the first interior root below a threshold of 10⁻¹¹ kg/s. Even if acceptable at each time step, a sequence of defects with the same sign may shift the computed bound at the last time step. The corrected variant interpolates the secant from the endpoint exhibiting the smallest absolute flow defect. It stores the best acceptable interior trial and continues refining as long as the proposed flow remains strictly within bounds and the absolute defect decreases. It also stops if an exact zero is reached or if sixteen evaluations have been performed. The resolution counter includes the last trial without improvement. The checks at both endpoints, the flow threshold, and the contact control remain unchanged. Neither the analytical flow solution nor its contact time are passed to this search.

## Hydraulic accuracy at the last time step

With the secant refined and the hydraulic relative tolerance of 10⁻¹¹, the profile test control has still rejected three out of four attempts. The log has the fingerprint SHA-256 `c110add16f9b3d60b06ca45ec7296de64f2cf62a42ae7498011c883b87b95330`. The values below are those of this failure, before the hydraulic precision was modified.

| Cells | Time step (s) | Maximum connection defect before the last time step (kg/s) | Defect at the upper bound of the last time step (kg/s) |
|---:|---:|---:|---:|
| 4 | 300 | 3.55 × 10⁻¹⁵ | +4.01 × 10⁻¹¹ |
| 8 | 150 | 4.44 × 10⁻¹⁵ | +2.79 × 10⁻¹² |
| 16 | 75 | 2.75 × 10⁻¹⁴ | +3.38 × 10⁻¹¹ |

At 5 100 s over four cells, the reservoir contains 4.13 × 10⁻⁹ kg less than the reference and the pipe is equally higher. The global discrepancy, of the order of 10⁻¹² kg, does not reveal this shift between the two inventories. The inlet bound of the last step depends solely on the reservoir inventory. The error reduces it by 1.38 × 10⁻¹¹ kg/s. At this bound, the requested flow from the pipe exceeds what the reservoir can supply beyond the port tolerance. The allowable interval no longer presents the required sign change.

The Newton step norm is relative. At a flow rate scale of 5 kg/s, 10⁻¹¹ corresponds to 5 × 10⁻¹¹ kg/s, above the connection threshold. The benchmark therefore tightens this single tolerance to 10⁻¹³ for all hydraulic resolutions, corresponding to 5 × 10⁻¹³ kg/s at this scale. The step norm alone does not bound the linepack error. The three-mesh checks always require closure at the maximum allowable flow and contact B07. It also verifies that a shortened step of 1 ms leaves the linepack strictly above its minimum, and that oversteps of 10 ns and 1 ms are rejected. No step endpoint is projected onto the minimum. The bounds, the secant, and independent criteria remain unchanged.

## Verification date: December 17, 2026

The four optimized profile tests have passed. The export contains seven trajectories, 256 accepted steps, and 1,316 resolutions for the connection. The independent reader has verified the two fixed references and accepted the seven trajectories. The largest accumulated absolute imbalance in the global balance is 7.28 × 10⁻¹¹ kg after ceiling.

| Cells | No linepack discharge (s) | First contact (s) | Reservoir inventory (kg) | Delivered mass (kg) |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 300 | 5 400 | 7 200 | 27 000 |
| 8 | 150 | 5 400 | 7 200 | 27 000 |
| 16 | 75 | 5 400 | 7 200 | 27 000 |

In steady state, the two inventories remain constant. On the control wave, the maximum pressure error decreases from 54.40 Pa to 27.38 Pa, then to 13.74 Pa for 16, 32, and 64 cells, respectively. The checks cover profiles and inventories at each instant. They measure no computational delay.

SHA-256 fingerprint of the export `c50897c859d74d4c70b61c46e1af7ed02d3a8ad879b7972b99b04713c597ca1f`.

## Domain

The affine regime is imposed at the initial time. It does not attest to the transient that would follow a sudden disruption from equilibrium. The wave tests the dynamics of a single mode without friction or convection, at constant temperature. The connection method is limited to one pipe and one constant phase per step. The benchmark stops at the first contact and does not distribute service deficit after saturation. It does not treat a storage withdrawal law, real expansion, mixtures, active equipment, or field measurements.
