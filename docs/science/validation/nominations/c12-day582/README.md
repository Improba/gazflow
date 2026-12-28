# C12 · Day with compression on GasLib-582

The [steady-state point with public withdrawals](../c12-582/README.md) provides the start of the two tests. The [protocol](protocol.json) was frozen prior to calculations under the SHA-256 fingerprint `99689b3e6a4432773c1e8bba62822629ca3cc74f29a50a4b33780e2a8e8a71ee`. The [Rust example](../../../../../back/crates/gazflow-io/examples/c12_day_582.rs) uses the same protocol with and without the [initial equilibrium control correction](../../transient/b14/equilibre-initial.md). It emits a JSON line for the start, each accepted step, and for the end or interruption.

## Conditions and scope

- The XML GasLib v2 and the nomination `cold_3104` are those of the benchmark [steady-state](../c12-582/README.md#reproduction-and-origin). Public flows, converted with 0.82 kg/m³, total 381,40867278 kg/s withdrawn. The initial state is computed. No telemetry confirms it.
- Study commands maintain station 5 in compression at 64 kg/s inlet, with `config_2`, `compressor_1`, ambient temperature of 288.15 K, and regulator set at 21 to 48 bar absolute. Source 28 is at 83.9 bar absolute. Its flow covers the initial fuel and also compensates for inventory variation. Its flow nomination is therefore not strictly imposed.
- The NoVa validator reinitializes 582 nodes, 609 arcs, and 160 boundaries. The transient calculation covers 568 nodes, 586 arcs, and 278 pipes. The six stockless islands, including `sink_21` with zero flow, maintain the analytical balance of C07 at 5 MPa. Independent checks reintroduce them at each time step to verify bounds, including the ports of closed equipment.
- Both models use Gaz H isothermal at 288.15 K, GERG-2008 direct, Colebrook-White, one cell per pipe, and no convective term. The steady-state evaluates volumetric density at the cell average pressure. The transient uses the average of densities at both ends. The daily balance compares the final inventory to the **initial transient inventory**. The discrepancy between these two definitions at the start is neither a gas delivery nor a consumption.

## Tests and rejections

The first test maintains all controls and withdrawals. Any deviation exceeding 1 Pa or 10⁻⁶ kg/s on operational nodes and arcs, including both pipe flows, invalidates this reference case. The transient model without derivatives must recognize the initial equilibrium with its usual tolerances of 10⁻⁸ on normalized residuals and relative pressure and density differences, and 10⁻¹² on the relative mass balance.

The second test requires an acceptable maintenance. Its modulation is synthetic. The withdrawal deviations in kg/s follow the linear segments below. All other values remain those from the maintenance state. The total flow at each instant and the daily mass of each customer are preserved.

| Time | 0 | 3 | 6 | 9 | 12 | 24 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `sink_122` | 0 | +1 | 0 | −1 | 0 | 0 |
| `sink_109` | 0 | −1 | 0 | +1 | 0 | 0 |

Both scenarios use Euler implicit scheme, 288 time steps of 300 s, without adaptation or reduction. The six hourly nodes are explicit, including both extremes. The [Python check](audit_day.py) rejects any missing, delayed, duplicated, or incomplete step. The 24 end-of-hour points are included in the samples. The response extremes pertain to observed steps. No continuous control between steps nor mesh convergence study is claimed.

The control reuses the XML readers from C07 and the checks from C12. It compares the schedule and injections against planned commands, then verifies pressures, flow rate bounds, directions, equipment, power, speed, outlet flow rates, and fuel. It recomputes each nodal balance and each cell accumulation from the two flow rates, densities, and the XML geometry. It uses densities from the solver. It does not recompute GERG properties, the full machine characteristic, or the momentum quantity.

The integrals use the flow rate at the end of the time step multiplied by 300 s. The external defect equals inputs minus deliveries, fuel, and inventory variation. Absolute limits are 10⁻⁷ kg for the final accumulated defect of the engine, 10⁻⁴ kg for the external balance, delivery, and daily delivery, and 1 kg for the terminal inventory variation. Local balances are controlled at 10⁻⁶ kg/s. Seven perturbations of the first sample evaluate the detection capability for flows, deliveries, fuel, speed, pressure, density, and published inventory.

## New comparison after density refinement

The [GERG inversion refinement](../../../model/01-gas.md) uses the recalculated pressure and the already available analytical derivative. The same [protocol](protocol.json) and the same steady-state initial condition are used for the four tests. The two days after correction satisfy the controls. The historical redistribution variant is rejected. Observations are [calculation logs](bilans.json), without new field measurements.

<!-- chiffres:masse582 -->
| Day | Cumulative solver residual (kg) | External balance (kg) | Sum of absolute local residuals (kg) | Verdict |
|---|---:|---:|---:|---|
| Hold, historical | 5.6519e−08 | −5.4628e−08 | 1.8073e−06 | Accepted |
| Redistribution, historical | 1.7495e−07 | −1.7595e−07 | 2.8610e−06 | Rejected |
| Hold, after correction | 3.8119e−08 | −3.3273e−08 | 5.1015e−07 | Accepted |
| Redistribution, after correction | 4.7221e−08 | −4.5547e−08 | 6.6407e−07 | Accepted |
<!-- fin:masse582 -->

The daily-end signed defects and the sum of absolute values have different definitions. The limit of 10⁻⁷ kg applies only to the first indicator. The [cell-by-cell reader](cell_errors.py) adds, without inter-pipe compensation, 278 × 288 absolute values of the difference between inventory variation and the integral of incoming flow minus outgoing flow. This sum also decreases. The comparison covers two campaigns with the same protocol and includes all other core evolutions occurring between the two. It does not isolate their individual effects.

For the two last runs, the delivery is 32,953,709.328 kg and the minimum pressure margin is 31,325 Pa. The inventory variation in redistribution is −0,00001564 kg. The pressure reference compensates the fuel and the inventory variation. The acceptance test focuses on the hydraulic integrity of two profiles. The [valuation of the two days](cout.md) recovers the same consumption to within 0.001 kg. It neither demonstrates savings nor optimality.

## Reproduction

Prepare the [steady-state log](../c12-582/README.md#reproduction-and-origin) and mount its directory on `/evidence` within the backend limited container. Run the maintenance from `/app/back`.

```sh
cargo run --locked --release -p gazflow-io --example c12_day_582 -- /evidence/c12-582.jsonl hold > /evidence/hold.jsonl
```

From the root of the repository, adapt `evidence` to the host's directory.

```sh
lot=docs/science/validation/nominations/c12-day582
evidence=/evidence
python3 -B -m unittest discover -s "$lot" -p test_day.py
python3 -B "$lot/audit_day.py" "$evidence/hold.jsonl" "$evidence/c12-582.jsonl" back/dat
```

After successful completion of this check only, launch the second calculation in the same container and restart from the host the two logs.

```sh
cargo run --locked --release -p gazflow-io --example c12_day_582 -- /evidence/c12-582.jsonl redistribute > /evidence/redistribute.jsonl
```

```sh
python3 -B "$lot/audit_day.py" "$evidence/redistribute.jsonl" "$evidence/c12-582.jsonl" back/dat --hold "$evidence/hold.jsonl"
```

The fingerprint of the sole lines `sample` compares trajectories independently of execution timestamps and initial diagnostics. The full logs remain outside the repository. The measurements distinguish preparation from departure and integration with sample writing, excluding compilation and Python checks. `VmHWM` is the maximum resident size of the Rust process in KiB. Each run is a unique submission, without command search, price budget, or upstream cost assumptions. The run evaluates a hydraulic replay on given state. Optimality, real-time control, and resource allocation across multiple scenarios remain outside this scope.

## Local balance reconciliation

Preserve the JSON reports produced by the two calls to `audit_day.py` above in `hold.audit.json` and `redistribute.audit.json`, alongside the corresponding logs. From the root of the repository, after their checks, execute the following two reads.

```sh
for trial in hold redistribute
do
  python3 -B "$lot/cell_errors.py" . back/dat "$evidence/c12-582.jsonl" \
    "$evidence/$trial.jsonl" "$evidence/$trial.audit.json"
done
```

The reader verifies the log fingerprint against its own audit. Timestamps and durations may vary during a replay. Compare numerical results, the protocol, and sample fingerprints.
