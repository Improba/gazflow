# R08 · Regulate a departure from GasLib-4197

To recalculate series A to G without historical logs, follow the [independent replay without sonde](reproduce.md). Archived commands and their readers remain unchanged.

The experiment compares the two steady-state initializations of C05 on `hot_2476`. State A resumes the fully open setting. State B adds only a downstream pressure setpoint to the regulator `controlValve_116`. Each state recharges the network without a cold start. The model retains the global gas mass, Papay's law, a 2 km mesh, the 32 injections from non-source locations, the reference imposed at `source_11`, and the C05 nomenclature. No temporal integration is performed.

## Why this starting point?

In the XML, the output at the lowest ceiling belongs to a group of four nodes fed exclusively by this device. The only downstream flow rate specified is the withdrawal from `sink_926`, 102,770033711 m³ normal/h. Its pressure interval ranging from 131 325 to 152 325 Pa absolute leads to attempting the middle value, 141 825 Pa, as the downstream valve setpoint. The outlet pressure remains to be measured. Control B is a hypothesis intended for the benchmark.

In the forward direction, the two fixed losses of 100 000 Pa remain applied. The upstream valve pressure must reach at least 341 825 Pa to maintain setpoint B. A strictly positive margin is required to identify active regulation. The internal differential is the upstream pressure minus the downstream pressure minus 200 000 Pa. It must remain between 0 and 12 000 000 Pa. The valve boundaries are treated separately. The upstream limit is at a minimum of 151 325 Pa and the downstream limit at a maximum of 1 101 325 Pa. A technical out-of-bounds mode on A is preserved in the record.

## Execution

Provide to the container the GasLib-4197 corpus in `back/dat`. From the repository root, set `DAT` to this same corpus on the host side and set `OUT` to an existing directory outside the repository.

```sh
python3 -B scripts/r08-4197/test_read.py
python3 -B scripts/r08-4197/test_corpus.py "$DAT"
python3 -B scripts/r08-4197/test_islands.py "$DAT"
docker compose run --rm --no-deps -T back cargo test --locked --release \
  -p gazflow-io --test r08_4197 -- --ignored --test-threads=1 --nocapture \
  > "$OUT/r08.log" 2>&1
python3 -B scripts/r08-4197/read.py "$DAT" "$OUT/r08.log" > "$OUT/r08.json"
```

Both Rust tests must have produced their recordings. An explicit solver rejection is a valid observation and its diagnosis is preserved. A compilation error, a panic, or a truncated pair invalidates the proof. The reader returns 0 for a locally established effect, 2 for absence of proof or solver rejection, 1 for an unreadable or inconsistent log. The log and report are preserved regardless of the outcome. Detailed calculation outputs remain outside the repository.

## Criteria set prior to testing

- Verify the three XML fingerprints and the consistency of the network, gas, and initial control settings. The Rust test builds B by changing only the setpoint.
- Check the 4,197 node and injection pressures, the 4,466 directed flows, the normal densities of the 1,009 outputs, and the internal boundaries of the 4,292 cells in the 3,537 pipes. Node and pipe pressures are controlled without tolerance against published limits.
- Recompute nodal and total balances via compensated summation. The absolute value and deviation of each injection from its nominal value-including reference values-must remain below 10⁻¹² times the injected mass flow rate. The verification converts volumes using locally computed gas densities and published normal densities at sources. The outlet volume at the start is also compared with a relative error maximum of 10⁻¹². Published standards remain subject to original thresholds.
- Accept a local effect if A causes the output to exceed limits with direct flow and no additional expansion, and if B effectively regulates in the direct direction with all locally non-negative margins. Verify the two control pressures and the valve opening loss of A to within 1 Pa, independently of strict limit controls. Read the flow margins in thousands of normal m³/h on the single feeding branch.
- Compare nodal and pipe violations that have appeared or been resolved in the rest of the network. A local success never establishes global feasibility. The behavior of other devices, temporal stability, and real-time control availability remain to be studied. Non-convergence does not prove physical impossibility.

Data source [GasLib](https://gaslib.zib.de/data.html), project BMWi 0328006, © 2013 FAU Erlangen-Nuremberg, HU Berlin, LU Hannover, TU Darmstadt, University Duisburg-Essen, WIAS Berlin, Zuse Institute Berlin. [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Pfetsch et al. (2012), *Validation of Nominations in Gas Network Optimization: Models, Methods, and Solutions*, ZIB-Report 12-41.

## Replay after rejection of the first benchmark

The `a6fcd1812c464ecad56e613fb9cc617e6f8acca79099ae682729e339d92e1115` fingerprint log records two failures of assertion at line 154 after convergence. The test incorrectly required that all zones maintain an absolute physical reference once regulators are activated on their active branch. This first log provides neither location nor values of anchoring points. The `r08-islands/v1` protocol preserves the fingerprints of controls A and B, of the gas, and of the network from this initial attempt. It publishes the operating modes and all numerical references prior to checking their pressures.

The [independent reader](islands.py) starts from the XML topology and naming. It disables the 103 in-service regulators without branching and retains the 17 branches. The stopped stations already have an external path without loss. A total of 39 components is obtained. Eight components have neither imposed reference nor non-zero injection or withdrawal. These eight trees group 36 nodes, disconnected from the reference and from the studied branch. Their 13 boundaries consist exclusively of regulators without setpoint. No non-zero injection is allowed in these components.

| XML representative | Nodes | Inbound regulators | Outbound regulators |
| --- | ---: | --- | --- |
| innode_1256 | 7 | 59 | none |
| innode_1492 | 3 | none | 69 |
| innode_2274 | 9 | 110 | 100 |
| innode_2823 | 8 | 18 | none |
| innode_3133 | 2 | none | 40, 78 |
| innode_3139 | 2 | 83 | 81 |
| innode_3204 | 1 | 117 | none |
| innode_978 | 4 | 36, 37, 38 | none |

In-service regulators prohibit reverse flow. Thus, the conservation requirement imposes a zero flow on six one-way cuts. The other two components can be traversed. The reader then requires a positive flow at both boundaries and prohibits any anchoring. In all other cases, all boundary and internal tree flows must be zero within the solver's continuity tolerance, 10⁻¹² times the flow scale. This scale is reconstructed by grouping lossless links and aggregating imposed injections, excluding the reference.

A zero flow is insufficient to determine anchoring. For each boundary, the reader computes the closure margin D, defined as the downstream pressure minus the upstream pressure plus the two fixed losses. In the [projection law](../../back/crates/gazflow-core/src/elements/complementarity.rs), the pressure link disappears at the lower bound only when the normalized flow minus D / 10 101 325 is strictly negative. Equality preserves the link. The [Newton control](../../back/crates/gazflow-core/src/steady/newton.rs) therefore requires only a free reference level when all links are cut and no mass is transferred. The representative of each of these trees is the first identifier in lexicographical order. The reader requires equality between the expected and published sets for each state, as well as a positive, finite, and consistent anchoring pressure, accurate to 1 Pa.

The detailed outputs list the eight zones, including cut flows, margins, and numerical reference values. A difference in the set of anchoring points between A and B is reported. Their pressures are conventional and remain within the global count of violations. The balance, service, and departure margin requirements of the studied initial state remain unchanged.

The [grouped protocol C](group.md) uses the archived A/B log and a distinct Rust target to test three other starts simultaneously.
