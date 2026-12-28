# GasLib-582, hypothesis A-H1

At the audited commit `45037d4`, the GasLib-582 graph contains a path composed exclusively of valves and short connections between ports of four of its five stations. The selected paths and signed flows are listed in the [report of the two calculations](raw-comparison.json). Paths are searched in the undirected graph of only open valves and short pipes. Closing valves 1, 9, 10, 20, and 25 cuts all these paths while preserving the stations and pipes of the network.

The historical script `scripts/bench-gaslib-582.sh nominal` is replayed in measurement mode with robust pre-tuning, using `nomination_mild_618.scn`. The [instrumentation patch](historical-probe.patch) exports the latest iteration and enables the five closures. The flow rates below correspond to the solver iteration before potential replacement of the flow rate used in the maps. The historical unit is normal volume per second.

| Station | External by-passes open, Nm³/s | Five valves closed, Nm³/s |
|---|---:|---:|
| 1 | 18 869.20 | −21 053.64 |
| 2 | 18 236.78 | 20 303.55 |
| 3 | 17 856.73 | 19 037.38 |
| 4 | 8 842.29 | 0.032 |
| 5 | 259.67 | 259.61 |

Both calculations reach the demand scale 1, with a maximum imbalance of `sink_88` at 7.17939 and 7.17933 Nm³/s, for a tolerance of 0.003. The main circulation disappears at the fourth node. The first three nodes retain flow rates of the order of 10⁴ Nm³/s after closure of the passive direct links. Partial states confirm the observed magnitude and the presence of paths. The closure test does not establish the causal link proposed between these paths and the historical floor of 2.045 Nm³ in the v17 control setting. The two iterations remain non-converged and do not reveal any physical impossibility in the nomination.

The same record distinguishes the station gross flow and the input used for its map. With the by-passes open, station 1 carries 18,869.20 Nm³/s in the iteration. The map receives 90.13 Nm³/s. The result is preserved as reference A-M17.

## Reproduction

In a copy of `45037d4`, apply the patch, prepare the GasLib-582 corpus with the specified nomination, and mount an inscribable directory on `/evidence` within the computation container. Fix `GAZFLOW_582_BENCH_OUT=/evidence/report.json`. Run the nominal benchmark first, then in a second results directory with `AUDIT_EXTERNAL_BYPASSES=closed`. The patch records branch attributes, pressures, and gross flows in `/evidence/iterate.json`. Both comparisons use the same release compilation.

## Steady-state study v2 with fixed controls

The [v2 report](v2-fixed-commands.json) covers 582 nodes, 609 branches, and flows of `nomination_mild_618` at scale 1. Source 14 fixes pressure at its upper bound of 86.01325 bar absolute. Its nomination of 0 kg/s is preserved for comparison and its anchoring flow is free. The study declares the mixture Gaz H, GERG-2008 at 288.15 K, and the normal density of source 14 (0.82 kg/m³) for terminals without specific data. The scenario probability is a statistical metadata. It does not weight any flow.

The five stations receive a setpoint of 55 bar absolute. Stations 1 to 4 use `config_1`, while station 5 uses `config_2`. Pressure regulators with a declared bypass are placed in bypass; all others operate at 35 bar absolute. The selected controls here do not constitute a feasibility search for the nomination.

| Variant | Status | Diagnosis |
|---|---|---|
| External paths open | `ill_posed` | The two ports of station 1 belong to the same contracted pressure group. |
| Same study, regulator 1 closed | `ill_posed` | Same conflict at station 1 |
| Regulator 1 and five external valves closed | `not_converged` | Numerical pivot is zero. Structural rank 574/575 in the current mode Jacobian, with balances and pressures at `innode_10`, `sink_1` and `source_21`. After continuation, worst balance at `innode_10`, −8.388144 kg/s. Relative imbalance 1 and dimensionless hydraulic residual maximum 0.88894. |

The backend faer 0.22.6 signals an exactly zero pivot via a panic message on stderr. The kernel intercepts this factorization termination and returns the diagnosis. This rank corresponds to a current mode and does not resolve the feasibility of the nomination. No operating point or active constraint is certified in these three runs. To reproduce the trace, mount the GasLib-582 files and the `Nominations-582-v2-20211129` directory, then execute `cargo run --locked -p gazflow-io --example diagnose_gaslib582` within the backend container. Each variant carries its own condition fingerprint.
