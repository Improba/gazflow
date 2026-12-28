# Final Newton refinement on active networks

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**The 24 default output settings retain the same fingerprints.** On the eight tight continuity paths, the operating modes remain identical and the cumulative mass defect maximum decreases. One path requires further factorization. The tests are conducted on two fictitious small networks, each for three minutes. They neither measure the precision gain on the field nor the cost of a full day’s operation.

## When the solver intervenes

The [calculation rule](../../../model/07-numerics.md#precision-close-to-rounding) reserves additional work for active networks at demands `continuity_tolerance ≤ 64 ε` (approximately 1.42 × 10⁻¹⁴). The default value is 10⁻¹². The rule reuses the threshold used for passive steps, applying it here to the local balance. This allows handling of a [repeated continuity defect](../replan49/README.md#why-the-defect-persists) without modifying the integrator, the convergence criteria, or the sum of flows. Tolerances of C are sufficient to trigger computation on E and F.

The last correction reuses the direction that confirms convergence. It may incur a differentiated assembly, a check of anchors, and two reads of hydraulic results without detail to compare modes. The required reduction pertains to the overall merit of the system, which may decrease without improving each term. On rejection, the solver retains the already converged solution and its ratio. An accepted correction counts as an iteration. The public report does not distinguish the reasons for rejecting this optional correction. Solver failures and physical checks of the retained state maintain their usual scope.

## Reject a numerical switch

The [test](../../../../../back/crates/gazflow-core/tests/transient_active_refinement.rs) first isolates an ideal valve between a source at 30 bar and a suction. Pressures are equal, and the reference flow rate is 1 kg/s. The balance correction reduces the flow by 2 × 10⁻¹⁸ kg/s. Two starting positions allow distinguishing a flow-passing correction from crossing the coincidence boundary. In the second case, the demand equals the relative tolerance multiplied by the reference, minus 10⁻¹⁸ kg/s.

On seven tolerance pairs, four activate the test. At unchanged mode, these four computations consume their sole allowed iteration and eliminate the defect. They all reject crossing the boundary. The other three pairs maintain the initial flow in both cases, including at continuity `65 ε`. The fourteen computations each use a factorization. The test verifies the mode, the flow, the balance ratio, and the step norm.

## Preserve physical changes

The valve feeds the outlet in parallel with a pipe. The suction varies from 2 to 28 kg/s and returns to 2 kg/s, which opens and then closes the valve. On the second network, a pressure regulator in series precedes the pipe. The source increases from 2,999,000 to 3,001,000 Pa and then returns to its initial pressure. The regulator leaves full opening, holds at 3,000,000 Pa, and then returns to full opening. The two 1 km pipes have four cells of 250 m each. The gas is ideal at 300 K.

Starting from the same steady state, six imposed time steps of 30 s successively apply the low value, three times the high value, and twice the low value. The two TR-BDF2 stages receive the same setpoint for each time step. The test requires the two switching events at time steps 2 and 5, no other signal of change, adherence to the three Newton norms, and an absolute balance defect per time step and cumulatively below or equal to 10⁻⁸ kg.

The table gives the maximum absolute cumulative value over the six time steps in **10⁻¹² kg**, followed by the number of iterations and factorizations along the path. The arrow goes from the [revision 4183e1a](baseline.txt) to the [refiner with refinement](current.txt). The couples indicate the relative tolerance and the continuity tolerance.

| Component | Integrator | Tolerances | Maximum defect | Iterations | Factorizations |
|---|---|---|---:|---:|---:|
| Check valve | Euler | 2 × 10⁻¹³, 10⁻¹⁴ | 0.842 → 0.257 | 24 → 28 | 30 → 30 |
| Check valve | Euler | 10⁻¹¹, 64 ε | 1.461 → 0.842 | 21 → 25 | 27 → 27 |
| Check valve | TR-BDF2 | 2 × 10⁻¹³, 10⁻¹⁴ | 0.763 → 0.738 | 40 → 46 | 50 → 51 |
| Check valve | TR-BDF2 | 10⁻¹¹, 64 ε | 1.482 → 0.837 | 33 → 38 | 45 → 45 |
| Regulator | Euler | 2 × 10⁻¹³, 10⁻¹⁴ | 1.401 → 1.104 | 11 → 16 | 17 → 17 |
| Regulator | Euler | 10⁻¹¹, 64 ε | 1.401 → 1.104 | 11 → 16 | 17 → 17 |
| Regulator | TR-BDF2 | 2 × 10⁻¹³, 10⁻¹⁴ | 1.807 → 0.472 | 22 → 30 | 34 → 34 |
| Regulator | TR-BDF2 | 10⁻¹¹, 64 ε | 1.807 → 0.472 | 22 → 30 | 34 → 34 |

A correction does not factorize an additional matrix. Conversely, the state transmitted to the next stage may change its cost. With default settings, the four paths maintain a total of 80 iterations and 116 factorizations. The counting does not measure computation time.

## Reproduction

In the backend container limited to two CPU cores, starting from `/app/back`, use the standard test profile without additional Cargo options. Keep both off-storage logs and separate Cargo targets or force recompilation of the library between the two measurements. The first measurement uses the sources from `4183e1a` with only the test file added identically. The second measurement uses the current engine. Compare the output lines starting from `regulator=`. Each `trace` is the SHA-256 of the concatenation of the six serialized solutions by `serde_json`. The exact values depend on the platform and the version embedded in the model.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1
echo '26f1951c85109afe71b2dee231bc5afa8acc8b0049c01ea90fe5ddfdc5a63bd0  crates/gazflow-core/tests/transient_active_refinement.rs' | sha256sum -c -
cargo test --locked --offline -p gazflow-core --test transient_active_refinement physical_changes -- --nocapture
```

On the current engine, also run the rejections and Newton tests.

```sh
cargo test --locked --offline -p gazflow-core --test transient_active_refinement
cargo test --locked --offline -p gazflow-core --lib steady::newton
```

### Reproduce the historical correction from campaign 49

Use the [procedure from campaign 49](../replan49/reproduction.md) in a disposable copy of **4183e1a** for all historical variants. Variants C and D use the intact library. For variants E and F, apply the Newton correction on a second copy of this same revision. The check below, starting from the root of the intact copy, verifies the two fingerprints of the [protocol E](../replan49/protocole_e.json) without modifying the sources. The historical procedure then applies the correction in the second copy before compilation.

```sh
set -eu
file=back/crates/gazflow-core/src/steady/newton.rs
lot=docs/science/validation/planning/replan49
echo "7039dbd65d92fecdbb4fa371aca660f24fd40c4b7aaa6a19eae19670f7947f66  $file" | sha256sum -c -
tmp=$(mktemp -d)
patch --batch --fuzz=0 -s -o "$tmp/newton.rs" "$file" < "$lot/newton.patch"
echo "f15ccb6b5d30bc1e7555dd4c3c07ba965caa80e4d39578f9d9d449410b70bd9c  $tmp/newton.rs" | sha256sum -c -
```
