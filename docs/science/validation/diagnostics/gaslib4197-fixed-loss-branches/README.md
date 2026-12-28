# Diagnosis of fixed losses in GasLib-4197

Since lot A1, the `pressureLossIn` and `pressureLossOut` losses of the GasLib regulators are comparable in operation without physical reference flow. They follow the same regularization near zero flow as the fixed resistances studied here. The diagnosis below concerns the passive reduction of the initial scenario. Published output nominations continue to require a normal volumetric density to convert their flows into kg/s. [Element list](../../../model/03-elements.md#regulator-in-service)

## Boundary contradiction in the initial scenario

Performance reduction removes active components and sets a fixed pressure of 60 bar absolute per component. Removal of `controlValve_28`, the sole link of `sink_178`, isolates this node. Preparation then fixes `p(sink_178) = 6 000 000 Pa`, and the imported network carries the bound `p(sink_178) ≤ 4 701 325 Pa`. The contradiction arises on a single node, independently of the EOS, Newton tolerance, and flow rate conversion. Mode `certificate` verifies these three facts along the import path and original reduction. [GasLib Files](https://gaslib.zib.de/testData.html)

The steady-state simulation evaluates the equations under imposed controls. Section §4.8 checks bounds on the simulation result for feasibility verdict. The certificate sentinel thus controls scenario preparation within bounded constraints. The equations and the solver's convergence verdict remain unchanged.

The [autonomous sentinel](../../../../../back/crates/gazflow-io/tests/steady_bench_conditions.rs) reproduces the initial preparation using the actual corpus and checks rejection prior to timing, without applying the enumeration patch.

```sh
cargo test --locked --offline -p gazflow-io --test steady_bench_conditions
```

## Analytical cycle

Two nodes A and B are connected by two resistances of 0.5 bar, oriented A → B and B → A. A pressure of 60 bar absolute is imposed at node A, and no flow is prescribed at node B. The balance imposes the same flow in both directions.

- With equal signs, the sum of the two pressure drops over the cycle equals ±1 bar. Pressure constraints are contradictory.
- With opposite signs, the sum is zero. Depending on the branch, B equals either 59.5 or 60.5 bar absolute. Circulation remains free in the only equalities, which explains the deficient rank detected in the four oriented formulations. On each compatible branch, the two original inequalities impose that circulation must be both positive or zero and negative or zero. Flow is exactly zero, and both pressure states are admissible.

## Enumeration over a component of 776 nodes

The `resistor_20` component retains its 826 links, its anchor `source_1`, and its 205 withdrawals from the initial scenario. The diagnosis retains GERG direct, an 80-iteration budget, and all initial parameters. For the auxiliary resolution, each of the six fixed losses is written as `Δp = s ξ` with `s ∈ {−1, +1}`. The resistances are ordered as in the file: `resistor_1`, `resistor_2`, `resistor_13`, `resistor_16`, `resistor_19`, `resistor_20`. A bit set to 1 indicates a positive sign.

The 64 systems converge in six iterations. Across all branches, the maximum normalized hydraulic residuals is `8,14e-16` and the largest absolute mass imbalance is `2,63e-15 kg/s`. The final check reconstructs the original pipe and resistance residuals, all balances, imposed pressures, and bounds. For each fixed loss, it separately controls `|Δp| = ξ` and `q Δp ≥ 0`, with signed flow rates and pressure drops in the stored orientation. Sumps are negative injections. Volumetric flow bounds are converted by the importer into kg/s using declared local densities and the GERG methane normal density at 101 325 Pa and 273.15 K. [Law of fixed loss resistances, equations 10a and 10b](https://www.osti.gov/servlets/purl/1896440#page=8) [Units and GasLib schema](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=150)

No computed branch satisfies the flow direction across all fixed losses. Each also exceeds the same 11 pressure limits. For example, `sink_7` ranges between 59.16373 and 60.15873 bar absolute, against a limit of 36.31325 bar absolute. The enumeration provides one point per branch and does not guarantee the uniqueness of these points. Therefore, it does not constitute a proof of hydraulic infeasibility of the component. The singleton certificate demonstrates incompatibility of the complete scenario with the published bounds.

To proceed with the complete scenario, an acceptable anchoring pressure or a reduction topology explicitly providing `sink_178` is required. To proceed with the isolated component, organ control commands and consistent nominations aligned with pressure zones, or an independent reference case satisfying the equations and bounds of this component, are required.

## Work copy reproduction

Apply [diagnostic.patch](diagnostic.patch) to a copy of commit `6a7853b` with `git apply --unidiff-zero /chemin/vers/diagnostic.patch`. This is a diagnostic tool to be kept outside the published core. The GasLib files remain external.

| File | SHA-256 |
|---|---|
| `GasLib-4197.net` | `fc7b6837dd0ea2189df97f1c6b580299811ebae5f46f529a578ae016b6c694b1` |
| `GasLib-4197.cs` | `f52af22b29a790480f7ca8e291dd5de7f0f4bbed0094cf6e2e2c88d2b43ca338` |

In Docker Rust 1.88, with the corpus mounted read-only under `back/dat`, execute from the Cargo workspace in this order.

```sh
GAZFLOW_SIGN_DIAGNOSTIC=small RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- --noplot
GAZFLOW_SIGN_DIAGNOSTIC=certificate RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- --noplot
GAZFLOW_SIGN_DIAGNOSTIC=component RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- --noplot
```

[Results of 64 branches](branches.json)
