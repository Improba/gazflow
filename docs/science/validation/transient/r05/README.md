# R05 · Ideal reservoir feeding a resistance with no volume

This synthetic benchmark studies the feedback between the [autonomous reservoir B07](../b07-reservoir.md) and a two-node steady-state network. The inventory, absolute pressure, and exchanged masses are observed separately. In the first test, the downstream pressure controls the withdrawal. In the second, the network receives only the demand admitted by the reservoir.

The [criteria defined before the test](criteres.md) include the analytical solution and thresholds. The [Rust program](../../../../../back/crates/gazflow-study/examples/reservoir_r05.rs) does not modify any default settings. The reservoir's HTTP service remains autonomous.

## Coupling

Node `tank` imposes the absolute pressure provided by the [inventory law](../../../model/11-reservoir.md). Node `load` either fixes an absolute pressure or a negative mass injection. At each resolution, `PreparedSteady` computes the flow rate of link `port`, oriented from `tank` to `load`, and the injections at both nodes. The reservoir receives a positive or zero external feed and positively accounts for the mass withdrawn. The network injects this same mass at node `tank`.

The [local resistance](../../../model/02-pipe.md) stores no mass. This assumption allows controlling the combined balance with the actual flow delivered downstream. For time step `h`, the residue in kg is `m_fin − m_début − m_injecté − h × injection_aval`. A pipe with non-zero volume would require accounting for its own inventory variation.

### Downstream pressure fixed

The benchmark calls the steady-state solver twice per time step. It first computes the initial flow, then provisionally advances the inventory by half a step at this flow. It solves the network at the new pressure and applies the obtained flow over the full step, starting from the initial inventory. Only this last transfer enters the balance. The external feed is zero.

The time step is rejected if a hydraulic solution fails, if a flow would require gas return or exceeds capacity, if the available inventory is insufficient, or if the calculated pressure drops below the downstream pressure. The check applies to discrete evaluations of the benchmark. The program does not seek the exact instant of equality and simulates no reverse flow.

### Requested flow

The benchmark calls B07 with constant demand and supply. If saturation modifies the current flow during a time step, it requests a subdivision at the contact. On admissible intervals, the served flow remains constant and the inventory varies linearly or stays fixed. The inventory pressure at mid-step and the served flow then determine the downstream pressure. The unserved demand remains visible. A cut and a restart are verified in the tests.

At 3 600 s, the reference R05 reaches 7 200 kg according to the analytical balance. The contact does not represent an instantaneous deficit of 1 200 kg. This deficit accumulates over the remaining 400 s with a demand of 5 kg/s and a delivery of 2 kg/s. The published time interval describes the resolution of contact restitution.

## Reproduction

From the root of the depot, on the isolated Docker benchmark, run the tests for the autonomous reservoir followed by those for coupling.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test reservoir
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --example reservoir_r05
docker compose run --rm --no-deps -T back cargo run --locked -p gazflow-study --example reservoir_r05 > r05.json
```

The JSON provides the three pressure downstream time series in `pressure_control` and the 4 000 s marker in `fixed_demand`. The fields `start` and `end` describe the reservoir at the step boundaries. The values of `network` describe the network at mid-step. Masses are specific to each step and contact times are counted from the start of the study. The first contact in the time series is the first field `contact` populated.

## Measurements from December 17, 2026

The four Rust example tests and the Clippy control with blocking warnings have succeeded. The benchmark export contains 28 pressure-driven steps and 10 demand-driven steps. The cut, restart, balance, and rejection tests are executed in the Rust tests. The JSON does not contain their trajectories.

The [independent Python control](verifier.py) reads the decimal numbers from the JSON with a calculation precision of 55 digits. It avoids the hyperbolic formula used in the Rust tests. On the descending branch, the derivative of the flow law yields `m″ = κ² (m − 8000)`. The initial conditions yield `m(0) = 18000` and `m′(0) = −6000 κ`, from which

```text
m(t) = 8000 + 2000 exp(κt) + 8000 exp(−κt)
0 ≤ t < ln(2)/κ ≈ 558,17 s
```

The 240 s horizon remains before equilibrium. The reference value at this instant is 16 632.612167 kg and 2 494 891.825 Pa absolute. Signed errors are computed before rounding, the result of the benchmark minus the reference.

| Step | Inventory at 240 s (kg) | Inventory deviation (kg) | Pressure deviation (Pa) | Inventory error ratio |
| ---: | ---: | ---: | ---: | ---: |
| 60 s | 16 636.039458 | +3.427292 | +514.0938 | s.o. |
| 30 s | 16 633.431630 | +0.819464 | +122.9196 | 4.182 |
| 15 s | 16 632.812480 | +0.200314 | +30.0471 | 4.091 |

Both reports exceed three. At 15 s, the maximum deviations in linepack and pressure are those from the last line. They remain below 1 kg and 150 Pa. The 60 s time step exceeds both of these limits reserved for the fine time step. The observed reduction in error describes these temporal meshes and this time horizon.

Over the 38 time steps, the verification of signs and delivered quantities succeeds. The largest absolute difference between calculated pressure drop and unsmoothed law is 1.7581 × 10⁻⁶ Pa. The mass balance recalculated from exported decimal values shows a maximum absolute residual of 2.50 × 10⁻¹² kg per time step and 7.545 × 10⁻¹² kg cumulatively. The rounding of exported numbers explains that this recalculation may slightly differ from the binary residual published by the solver.

At requested flow rate, the first contact is signaled at 3 600 s within the restitution interval from 3 599.95 to 3 600 s. The delivered flow rate remains 5 kg/s on the step ending. It drops to 2 kg/s on the last step. At 4 000 s, the inventory is 7 200 kg and the pressure is 1 080 000 Pa absolute. The cumulative values are 8 000 kg injected, 18 800 kg delivered, and 1 200 kg unserved. The inventory, reservoir pressure, and balance deviations are zero over the ten exported steps.

The [step-to-step errors](ecarts.csv) preserve the published values and signed errors, including the cumulative residual since the start of each chronology. To reproduce them from `r05.json`, use Python 3 with no external dependencies.

```sh
R05=docs/science/validation/transient/r05
python3 -B "$R05/verifier.py" r05.json > r05-ecarts.csv
diff -u "$R05/ecarts.csv" r05-ecarts.csv
```

The validator checks tolerances on each chronology before CSV emission. A textual comparison of the CSV may reveal rounding differences between environments. The SHA-256 fingerprint of the verified JSON during this test is `bfc905521c954f1db709f594ec2cba6f34eb42bf73f8f594d6699a2d2e97d4d1`.

## Limitations of the proof

The balance check verifies numerical transfer. Comparison with the integrated trajectory validates the implementation of the ideal law under the benchmark assumptions. The [Castier et al. measurements](https://data.mendeley.com/datasets/7vny6sh8j2/1) and the [Jawad et al. study](https://doi.org/10.1016/j.psep.2019.11.032) concern two connected enclosures filled with air or helium with temperature evolution. Here, temperature remains imposed and only one enclosure evolves. No measurement from this publication serves as calibration or experimental validation.

The setup does not represent pipe inertia and waves, real thermal exchanges, geology, wells, or withdrawal laws for underground storage. It does not qualify as an industrial network. The integration of storage into a general transient study remains open.
