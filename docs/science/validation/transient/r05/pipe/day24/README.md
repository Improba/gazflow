# R05, a day with restart at minimum inventory

This experiment completes the [bench stopped at first contact](../README.md). The reservoir, distributed pipe, ideal gas, zero friction, initial controls, and three grids remain identical. The [protocol](criteria.en.md) specifies the equations, the feedback choice, a counterexample, and the thresholds set prior to integration.

The contact at 5 400 s does not imply that the inventory is zero. The reservoir then contains 7 200 kg and the pipe contains 3 600 kg. Further execution of the discharge command is prohibited. The test is set to 8 kg/s feed at contact, then to 5 kg/s at 10 800 s. The objective is to maintain a downstream withdrawal of 5 kg/s over the 86 400 s period, delivering a total of 432 000 kg, and to recover 27 000 kg in the two facilities combined. A simple daily mass balance with 5.2 kg/s after contact would be insufficient during the first pressure wave.

The [test Rust](../../../../../../../back/crates/gazflow-study/examples/reservoir_pipe_r05/day24.rs) starts from the fully accepted initial state. It verifies the identity of the profile and inventories with the previous recording, the instant and nature of the first contact. The restart phase must explicitly declare the same contact as the origin local to B07. The inventory must then strictly increase, and the upper bound must remain inaccessible on this step, even if all injected flow remained in the reservoir. This exception applies only to the already verified minimum departure. Internal contacts are still prohibited. The usual execution of `reservoir_pipe_r05` preserves its seven initial chronicles. No server route changes.

The [reader](verify24.py) calls the initial benchmark check over the entire discharge prefix. It then reconstructs, for each cell, the pressures and flow rates at all points along the pipe based on the analytical solution of the contact and the planned command. No measured value from the calculation output is used as input for recurrence. The reader checks the schedule, the contact, the restart, the two inventories, the mass at each port, the per-step and cumulative balances. Closure of the total inventory alone is insufficient for acceptance.

## Reproduction

From `/app/back` within the limited container, create an empty directory on `/evidence`. Files are created without overwrite permissions. No external corpus or IPOPT solver is required.

```sh
cargo test --locked --release -p gazflow-study --example reservoir_pipe_r05 -- --test-threads=1
GAZFLOW_R05_DAY_OUTPUT=/evidence/day24.json cargo test --locked --release -p gazflow-study --example reservoir_pipe_r05 day24::export_24h -- --ignored --exact --nocapture --test-threads=1
GAZFLOW_R05_DAY_OUTPUT=/evidence/day24-replay.json cargo test --locked --release -p gazflow-study --example reservoir_pipe_r05 day24::export_24h -- --ignored --exact --nocapture --test-threads=1
```

From the root of the repository, with output files accessible via the same paths, launch independent verification tests.

```sh
A=docs/science/validation/transient/r05/pipe/day24
python3 -B "$A/test_verify24.py"
python3 -B "$A/verify24.py" /evidence/day24.json --replay /evidence/day24-replay.json
```

A calculation error, a failed check, or differing bytes during replay prevents conclusion. Success applies only to this control and this model. After a flow discontinuity, time steps from 75 to 300 s do not resolve the first acoustic round-trip of 51.64 s. The discrete characteristics calculation verifies the scheme. The separate continuous analysis justifies the control between outputs. No result is directly extrapolatable to an underground storage facility or to the dynamics of a real installation.

## Results on the December 2026 benchmark

The two outputs are identical byte by byte. Their SHA-256 fingerprint is `4d112ddc5e7c9d77e2d37e1ff1cbaaef3a527907aec22210fd1b3a1c58c1e455`. The independent check recovers the 288, 576, and 1,152 steps on the three meshes. At contact at 5,400 s, the reservoir contains 7,200 kg and the pipe 3,600 kg. On each of the three meshes, 432,000 kg enters and 432,000 kg is delivered over the day. At 86,400 s, the inventories recover respectively 18,000 and 9,000 kg within less than 10⁻⁸ kg. The counterexample of constant supply after contact remains excluded by the continuous analysis.
