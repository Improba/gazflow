# C05 · Feed paths for sector 110

For `hot_2476`, a minimum of **two decision groups** must be deviated from in order to recover a path from each named withdrawal to an injection in the oriented graph of GasLib-4197. For each of the **16 still undecided nominations `cold` with authorized stockpiling**, a single deviation suffices for this criterion. Three minimal sets are established in both cases. A calculation including friction and gravity on the pipes of the sector provides the required pressure range at each studied inlet. [GasLib-4197 v1 Corpus](https://gaslib.zib.de/data.html)

| Studied modification | Affected group | Entry orientation of sector 110 |
| --- | --- | --- |
| Authorize active service of 110 | `dG_43` | `innode_3189` → `innode_3188` |
| Authorize opening of 421 | `dG_395` | `innode_2721` → `innode_2716` |
| Allow opening of 422 | `dG_396` | `innode_2719` → `sink_931`, in the reverse direction of the XML arc |

The three variants have the same cardinality. For `hot_2476`, each must be associated with an active service from 28 (`dG_42`) to deliver to `sink_178`. The demand at this outlet is zero in the 16 cases of `cold`. The comparison focuses on outlet accessibility and ignores the reference CDF without an equivalent in the network (`valve_22`). Potential import incompatibilities in derivation modes remain a qualification issue. [Documentation of GasLib decisions](https://gaslib.zib.de/documentation.html)

## Proof of minimality

The [reader](audit.py) reconstructs two components from the 4 197 nodes and 4 466 links. It allows every link in both directions except where all decisions require closure or internal bypasses are unavailable. Downstream of 28, only `sink_178` remains. The sector around 110 contains 29 nodes and its boundary consists of the four devices 110, 413, 421 and 422, each in a distinct group and inaccessible when the selected decisions are applied literally. None of the 17 nominations studied injects into this component. Withdrawal there is positive. Restoring only 413 connects seven more nodes without injection, even in the relaxed graph. Any path repair therefore requires changing one of the three groups in the table. When `sink_178` withdraws gas, its sole boundary requires a second, distinct group. [Initial cuts](../../../../../../scripts/r08-4197/structural.md)

To verify that this bound is reached, the reader sets the first decision published in each multiple-choice group, notably `dG_36_d_1` which opens valve 375. It applies closed states and authorized directions, excludes internally unavailable derivations, and starts from positive injection values for each nomination. With each of the three minimal changes, and with that of 28 when required, the search reaches all outlets with positive suction. The reference case with unchanged decisions leaves four outlets from 110 out of reach, as well as `sink_178` on `hot_2476`. Connectivity assigns to each arc a capacity of arbitrary magnitude of its declared sign. It neither resolves flow sharing nor pressure distribution across the rest of the network.

## Inlet pressure on pipes in the sector

The 26 pipes, their elevation differences, and the four withdrawals come from public files. The pipes form a tree structure with 27 nodes. For each individual inlet studied separately, the sum of withdrawals located downstream of each pipe fixes its signed flow rate. The model assumes a homogeneous isothermal gas at 281.15 K with an ideal equation of state, the molar mass and normal density of `source_11`, and a dynamic viscosity fixed at 1.1 × 10⁻⁵ Pa·s. The gas assumption is local. The composition of the branches in the complete network remains to be calculated. Darcy friction follows the Colebrook-White equation with a laminar-turbulent transition, preserving the published roughness values. The calculation conserves gravity on each slope and uses the version without convective term. [Steady-state pipe equations](../../../../model/02-pipe.md)

With the flow rate fixed, the square of the pressure satisfies a linear ordinary differential equation with constant coefficients along each pipe. It depends affinely and monotonically on the square of the inlet pressure of the tree. The calculation intersects the intervals provided by nodal minima and maxima and by pipe limits. The pressure profile within each pipe is monotonic, so the endpoints are also sufficient to verify its upper bound. For 421 and 422, the open valve maintains the pressure and the route leaves 100 with no flow. For the active 110, the gas passes through the connection 317 and the also active 100. The propagation of intervals takes into account the fixed losses at branches, the minimum inlet pressure, the maximum outlet pressure, and the internal reduction bounds of each of the two regulators. [Model of components](../../../../model/03-elements.md)

| Inlet and pressure at external bridge | `hot_2476`, absolute bar | 16 cases of `cold`, common envelope in absolute bar |
| --- | ---: | ---: |
| 110 active in series with 100 | 12.51325 to 101.01325 | 12.51325 to 101.01325 |
| 421 open | 7.01264 to 16.10427 | 7.14804 to 16.10819 |
| 422 open | 7.01393 to 16.10687 | 7.15237 to 16.11192 |

The table values are rounded inward to the intervals. The `cold` cases draw between 3 754.11 and 4 065.55 m³ normal/h in this sector, compared to 1 008.8973 m³ normal/h for `hot_2476`. The 51 cases associate each route with a nominal flow state and an inlet pressure within the interval. A fourth-order Runge-Kutta integration over 64 sub-intervals per pipe separately verifies the analytical pressure calculations. The largest discrepancy is 7.46 × 10⁻⁹ Pa when rounded up. Tests reject, in particular, a 20 bar pressure at the external node 421 and a maximum flow rate for line 110 below demand. The friction reference case reduces suction values by a factor of 1,000 to verify the sensitivity of the minimum inlet pressure.

## Scope for C05 and C12

The physical choice depends on the pressure **and** the available flow rate at the external branch, to be verified from the rest of the network. Entries via nodes 421 and 422 require a low external pressure, while the route via node 110 uses the sequential expansion of the two existing regulators. A steady-state network calculation will need to impose together the limits, operating modes, and suction values. The historical open benchmark displayed at least 91.12888 bar at all nodes, thus excluding the reuse of these pressures as external conditions in a variant 421 or 422.

The connectivity proof and local intervals pertain to hypothetical steady-state states after documented decision modifications. The 16 cases starting from an unbalanced state with free stockpiling remain undecided under the original decisions. A 24-hour comparison of policies C05 and the planning acceptance test C12 requires an initial state and a globally admissible scenario. [Benchmark C05](../README.md) · [Autonomy by stockpiling](../../../../../../scripts/r08-4197/inventory.md)

## Reproduction

Starting from the root of the depot, populate `DAT` with the local repository of the complete corpus. The reader validates the file fingerprints and confirms the 2,859 nominations. Audit and six tests run in standard Python, with the corpus read-only. Attribution and licensing are listed in the [A/B sheet](../../../../../../scripts/r08-4197/README.md).

```sh
a=docs/science/validation/transient/c05/repair
python3 -B "$a/audit.py" "$DAT"
DAT="$DAT" python3 -B -m unittest discover -s "$a" -v
```

The JSON report generated by this replay carries the SHA‑256 `faf2b9dee4a7f28a741b6f878fa97810e5fe4d1ec6861836941993abb1dcb95d` fingerprint. Decisions and negative reference cases are controlled by tests. The last digits of floating-point results may depend on the mathematical library.
