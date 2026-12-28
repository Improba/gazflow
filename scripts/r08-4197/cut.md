# R08 · Two closures around sink_517

In the [steady-state state I](sectors.md), the worst nodal margin is **−8 873 616.65 Pa**. The absolute pressure at `sink_517` reaches 9 574 941.65 Pa over a range of 301 325 to 701 325 Pa. The 545 nodal deviations are all overpressures. The outlet withdraws 102,455065152 m³ normal/h at `pipe_1753`. No pressure regulator is located on this terminal segment.

## What the bounds demonstrate

The passive component of `sink_517` includes 886 nodes, of which 151 are under overpressure. The minimum at `innode_1067` is 1 401 325 Pa. The ceiling at `sink_517` is 701 325 Pa. These bounds alone exclude a **uniform pressure** across the component. A variable pressure remains theoretically possible, as topography and losses occur in the pipes. Thus, one cannot conclude that the nomination is incompatible.

Regulators 72, 73, and 74 are in automatic closure in state I, with zero flow. The inflows to the studied sector pass through `valve_382` in reverse direction (1.083576 kg/s) and through `valve_412` in forward direction (0.922384 kg/s). Acting only on regulator setpoints would leave both supply paths open.

## A partial control action to be tested

The file `GasLib-4197-v1-20211129.cdf` imposes the closure of valves 382 and 412 in groups `dG_371` and `dG_388`. Valves 32 and 381 remain open according to `dG_54` and `dG_370`. The [Python reader](cut.py) verifies these four decisions and the file's fingerprint. The three regulators are absent from the decision groups. The J setpoints are simulation hypotheses. The rest of the I controls is preserved. This study does not validate the complete file. In particular, `dG_191` references `valve_22`, an absent node in the XML network.

Each individual closure leaves a passive path toward `innode_1067`. The two cuts define a sector comprising 140 nodes, 140 pipes, and one internal valve, with no source. The total 33 outputs amount to 8 687.876 m³ normal/h for `hot_2476`. The three regulators are then the only inputs. Their published maximum flow rates exceed each total withdrawal. The common preselection range spans from 301 325 to 701 325 Pa absolute. These controls do not resolve the hydraulic equations.

| Input | Maximum flow rate in m³ normal/h | Downstream setpoint in Pa absolute |
|---|---:|---:|
| `controlValve_72` | 36 000 | 501 325.000 |
| `controlValve_73` | 54 000 | 500 072.782 |
| `controlValve_74` | 10 000 | 496 975.488 |

The midpoint of the common range is applied to the highest of the three outlet pressures recorded in I. The same factor multiplies all other pressures in the sector, including internal pipe pressures. The setpoints use unrounded values. To initialize J, the inflows from valves 382 and 412 are redirected respectively by regulators 72 and 74. A breadth-first search takes a passive path on either side of these devices and adjusts flows according to the XML direction. Regulator 73 starts with zero flow. This initialization preserves mass balances. The final distribution is determined by the solver.

## Verification and reproduction

The local criterion requires the elimination of 32 nodal overflows and 105 pipe overflows in the sector, without any new occurrences elsewhere. The reader checks the service, mass balances, seven floating references, previous controls, branch pressures, fixed losses, and local flow limits using the normal density of the upstream mixture. The two closed valves must have zero flow and maintain a maximum differential of 12 MPa. At least one inlet must regulate in direct flow with a setpoint error equal to or less than 1 Pa. The others may be in automatic closure if their downstream pressure exceeds their setpoint. The two components resulting from the separation have withdrawals. The reader verifies that the cut does not affect the eight candidate islands or the flow scale used to control their references.

Starting from the root of the storage, use the external corpus `DAT`, the `I_LOG` log from the last validated step verified by [sectors.py](sectors.py), and a new absolute directory `OUT` outside the depot. The corpus, initializations, and logs remain outside the depot.

```sh
set -eu
a=scripts/r08-4197
python3 -B "$a/test_cut.py" "$DAT" "$I_LOG"
python3 -B "$a/cut.py" "$DAT" "$I_LOG" "$OUT" prepare
rc=0
docker compose run --rm --no-deps -T -v "$OUT/sector.json:/evidence/sector.json:ro" back \
  cargo test --locked --release -p gazflow-io --test r08_4197_cut cut_restart \
  -- --ignored --exact --nocapture > "$OUT/sector.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/status"
test "$rc" = 0
python3 -B "$a/test_cut.py" "$DAT" "$I_LOG" "$OUT"
python3 -B "$a/cut.py" "$DAT" "$I_LOG" "$OUT" > "$OUT/report.json"
```

The reader returns 0 for a locally established effect, 2 for an unsatisfied criterion or an explicit solver rejection, 1 for an inconsistent proof. The report and log are preserved in all cases. A numerical failure does not imply any physical impossibility. Global feasibility and day C05 remain outside the scope of J.

Sources, license, and attribution for GasLib are provided in the [A/B sheet](README.md).

## Result of J

The pressure of `sink_517` drops to **503 453.72 Pa absolute**, i.e. 197 871.28 Pa margin above the upper limit. The 72, 73, and 74 regulators operate at their respective setpoints with flow rates of 2 364.079, 5 734.270, and 589.527 m³ normal/h. The two closed valves have zero flow. Their margins above the maximum differential are 3.090 and 3.104 MPa. The 32 nodal and 105 pipe deviations disappear without any new pressure overstep. The seven floating references are preserved.

There remain **513 nodes and 1,465 pipes outside pressure limits**. The worst nodal margin is now at `sink_433`, with −8 869 510.32 Pa. The local criterion is satisfied for J. The contribution of each closure or individual regulation has not been measured.
