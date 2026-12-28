# C08 active · capacity and fuel reinforcement

The [Rust example](../../../../../../back/crates/gazflow-study/examples/c08_active.rs) compares two diameters on the same entry–station–pipe–delivery path. The station includes two alternative piston configurations. The [passive case](../README.md) of two parallel pipes remains the reference for independent paths of 3 and 5 kg/s. Here, machine redundancy does not protect the common pipe, the inlet, or the entire station.

The [criteria and counterexamples](criteria.en.md) and the [analytical reference](reference.py) were established prior to the first rejection. They define thermodynamic conditions, bounds, control domains, explored grid, costs, and expected decisions.

## Computation

1. For each diameter, establish the catalogue of unavailability events with `nova::contingency::catalogue`. Start from the initial network for each call to `contingency::prepare`. The loss of a piston physically removes the machine and its configuration. The selection of the other piston remains permissible. A station or pipe failure removes the connection. An input loss nullifies its available flow rate.
2. On a copy of the remaining topology, project the station onto a free link and call `nova::reinforcement::pipe_capacity`. Only this copy ignores consumption and pressures. Any deliverable flow on this single path requires at least as much mass at the inlet. The source thus retains its role as an upper bound for useful flow. A null cut closes the calculation without creating a fictitious steady-state point. This justification is specific to this reference case.
3. On the active network, apply the commands from [C07](../../c07/README.md) with `search_fixed_choices`, without classification adapter and without IPOPT. For the nine explored flows, traverse all remaining configurations. The nomination validator allows only the nomination overstepping covered by fuel. The physical node bound remains active. The strict test at 6 kg/s removes this authorization.
4. For each attempt, including rejections, restart the steady-state calculation followed by `verify_with_fuel` using the same command. Preserve the mode, speed, gross flow rate, fuel, delivery, and violated margins. A simulation error or a discrepancy between the two re-executions interrupts the export. The [Python control](verify.py) distinguishes insufficient pressure, a saturated source, and a nomination exceedance. Convergence of two calls to the same solver does not constitute an independent physical check. This check arises from the pipe equation and the analytical balance.
5. For each case, separate the highest verified delivery on the grid from the cut. Deduce the two service bounds of C08 and the demand margin increased by 10%. The absence of a re-execution leaves the verified margin absent. The grid contains both targets with reserve and both demands without reserve. The cost applies only to the nominal service without reserve. No failure price is assigned.

The calculation reuses the initial geometry results at horizons and in variants where the geometry remains in service. The 55 distinct studies, including the strict counter-test, represent 74 machine orders. The raw export includes problem identifiers C07, decisions, rejections, and prices. The reducer checks the fingerprints of the criteria and reference, the 74 orders, the exhaustive mesh of the benchmark, the two service schedules, and the update. It publishes the export fingerprint and the maximum pressure delivery deviation.

## Reproduction

Starting from the deposit root, perform light checks before the calculation. Python 3.10 or higher, standard library only.

```bash
D=docs/science/validation/nominations/c08/active
python3 -B "$D/reference.py"
python3 -B -m unittest discover -s "$D" -v
```

In the limited backend container, from `/app/back`, with an empty output directory mounted for writing and no external corpus, execute

```bash
cargo test --release --locked -p gazflow-study --example c08_active -- --test-threads=1
cargo run --release --locked -p gazflow-study --example c08_active > /out/c08-active.json
```

From the root of the repository with access to the output directory, check published values without relaunching the model.

```bash
python3 -B "$D/verify.py" /out/c08-active.json > /out/summary.json
```

## Limits

The example is synthetic and steady state. It does not modify the passive service and does not generalize to networked stations. Consumption setpoints and constant curves are imposed. Pressure losses follow the rough regime without slope. An observed capacity on a mesh is not a continuous optimum. The theoretical pressure limit of 6,5474686243 kg/s applies only to the first machine on the initial pipe. The worst N-1 includes all common cuts. The two 100-h blocks do not form an annual cost nor an operational cycle. No probability of unavailability, maintenance procedure, transient period, field observation, or GasLib conclusion is included in this comparison.
