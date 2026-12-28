# R08 · Closures imposed by data

**Output 178 is sufficient to exclude any complete CDF selection for `hot_2476` if the declared derivations are applied letter by letter.** The conclusion applies to the files and this interpretation. It assumes neither a command from N12 nor a pressure calculation.

1. The only incident connection to `sink_178` in the network is `controlValve_28`, from `sink_112` to `sink_178`. The nomination imposes a 855,740463203 m³ normal/h withdrawal. In steady state, with strictly positive normal density and no other injection, the mass flow rate of line 28 must be strictly positive.
2. The `dG_42` group offers only `dG_42_d_1`, with `value="1" mode="bypass"` for line 28. The [GasLib selection rule](https://gaslib.zib.de/documentation.html) requires a decision per group. The [decision scheme, page 167](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=167) defines the mode when it is specified.
3. Line 28 carries `internalBypassRequired="0"`. The [network scheme, page 90](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=90) then excludes internal derivation. Removing line 28 isolates the outlet, even if all other connections are available in both directions. Thus, no external derivation can serve it.

The [GazFlow command-line reader](../../back/crates/gazflow-io/src/v2/gaslib/decisions.rs) lists an internal derivation only when it is explicitly declared. If another interpretation implicitly allows an ideal connection on node 28, or if active regulation is authorized instead of the imposed mode, this certificate no longer applies. No general physical feasibility conclusion follows. The result remains valid even while disregarding the absent identifier `valve_22` from `dG_191`.

The [verification of 2,859 nominations](nominations.md) extends both cuts to the entire pinned corpus.

## A second imposed derivation

The closures 413, 421, and 422 of groups `dG_389`, `dG_395`, and `dG_396` leave a group of 29 nodes powered exclusively by the
110. Outputs 10, 929, 930, and 931 collectively require 1,008.8973 m³ normal/h, with no injection within the group. Node 110 must deliver. Here too, `dG_43` imposes a derivation, the network excludes an internal derivation, and no other supply path remains. Each of the two cuts is sufficient to exclude the strict model. The audit identifies a total of 40 regulators that must deliver in direct direction under the retained closures. This search for necessary conditions is not exhaustive.

## A decision excludes even if derivations are reinterpreted

Valve 375 belongs to `dG_36`. The reader temporarily disconnects valve 375 and regulators 52 and 84, while preserving all connections except common closures shared across all options of each group. It then reconstructs the component of `innode_3137` and reenumerates its **seven** boundary links within the full network.

* Valve 371 and regulators 23, 38, and 50 are closed by groups 13, 41, 38, and 8.
* Regulators 52 and 84 are oriented outward and do not have an internal derivation. In operation, they cannot supply this zone in reverse direction.
* The last link is 375, from `innode_3137` to `sink_89`.

The 66 nodes in this zone include four sources with zero nomination and six outputs with non-zero flow rates, all in suction mode. The outputs 253, 326, 546, 696, 699 and 700 require a total of 36 143,737697747 m³ normal/h. In steady-state operation without additional injection, the sum of the balances therefore implies **the open decision `dG_36_d_1` and a flow rate of `sink_89` from `innode_3137`**. The closed decision `dG_36_d_2` is excluded. This condition does not depend on the derivation groups 42 and 43. It does not imply any assumption of common density.

Even if reverse gross flows from both regulators were allowed, each regulator's `flowMin` of −0.001 thousand m³ normal/h would limit its return to at most 1 m³ normal/h. To supply the zone without using the 375, the ratio between the highest normal density at inlet and the lowest at suction points would then need to reach at least 18,071,8688488735. This bound arises from mass conservation. It makes no assumption about mixture density.

## Reproducible audit

The [reader](structural.py) verifies the fingerprints of the three XML files [GasLib-4197 v1](https://gaslib.zib.de/data.html). It searches for cuts at an inlet among all regulators, first on the entire topology, then after removing only the closed links within each regulator's group. A zone is retained if it has no source, no reversed nomination, no compression station, and a strictly positive suction. The reader renumbers the boundary on the full network. It publishes the closure groups used and the exact decimal nominations. Only their sign is involved in the mass-based reasoning.

```sh
python3 -B scripts/r08-4197/structural.py "$DAT"
python3 -B scripts/r08-4197/test_structural.py "$DAT"
```

A return of 0 indicates that the audit has succeeded. `mandatory_forward` provides necessary conditions on flow rates. `strict_bypass_conflicts` signals conflicts with an imposed derivation. The absence of a reference case does not prove feasibility. Additional tests include adding a parallel link or removing a demand and verify that the reference case disappears. Attribution and license in the [A/B sheet](README.md).
