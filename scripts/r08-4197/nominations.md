# R08 · The 2,859 nominations of GasLib-4197 v1

**None of the 2,859 nominations allows a steady-state start compliant with the published decisions and derivations, under strict interpretation.** Regulator 110 is sufficient to exclude all of them. Changing a nomination in this archive therefore does not unlock day C05.

A [separate calculation of extractable inventory](inventory.md) examines an unbalanced start and authorizes a 24-hour inventory reduction.

## File reading

The [GasLib documentation](https://gaslib.zib.de/documentation.html) requires a decision per group. The [decision schema, p. 163](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=163) makes the mode mandatory when specified for an open device. The [network schema, p. 90](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=90) excludes internal derivation when `internalBypassRequired="0"`. [Schmidt et al., §2.1.7 and §2.2.1](https://www.mdpi.com/2306-5729/2/4/40) specify the number of nominations and distinguish the derivation modeled in the regulator from that already represented in the topology.

An operational derivation can transport gas. The conflict arises from the absence of an authorized path for it to pass through. Groups 42 and 43 each impose a derivation, respectively at nodes 28 and 110. Both devices exclude internal derivation. The [cuts](structural.md) eliminate all external paths downstream of each, for node 110 after mandatory closures 413, 421, and 422. The reasoning remains valid by granting full freedom to all other controls and disregarding the missing reference to `valve_22`.

## Result by family

Each column counts the nominations presenting the indicated reference case. A single nomination may appear in multiple columns.

| Family | Nominations | Conflict 28 | Conflict 110 | Reverse opening required at node 375 |
|---|---:|---:|---:|---:|
| cold | 699 | 683 | 699 | 0 |
| cool | 584 | 584 | 584 | 29 |
| hot | 452 | 452 | 452 | 436 |
| mild | 464 | 456 | 464 | 53 |
| warm | 660 | 660 | 660 | 647 |
| Total | 2 859 | 2 835 | 2 859 | 1 165 |

The 24 cases without withdrawal at `sink_178` escape the reference case of node 28. For each of them, as for the rest of the corpus, no injection occurs at the 29 nodes downstream of node 110. The sum of withdrawals at outlets 10, 929, 930, and 931 reaches its minimum on `warm_0327` at 303,551401443 m³ normal/h. Only the signs and positivity of volumetric masses are involved in the mass deficit proof.

For valve 375, the control considers the 17 exits and four sources of the sector, including zero flows from `hot_2476`. If regulators 52 and 84 can only discharge in the direct direction, then 1,165 cases with withdrawal and no injection impose `dG_36_d_1`, with flow from `sink_89` to `innode_3137`. The remaining 1,694 cases remain undecided regarding this valve. Sign-based control does not compare gas volumes of potentially different densities.

## Scope over a day

By maintaining one of these nominations and the mandatory closures, the 110 kV sector would lose mass strictly over 24 hours. Therefore, returning to the initial inventory **within this sector** is also excluded, even if the overall network inventory could recover. This proof does not quantify the autonomy of a sector drawing from its pipes starting from an independent initial state. It does not extend to tests involving an ideal connection added, a modified operating mode, or valves reopened. Any such study must clearly specify its deviations from the network or published decisions.

## Reproduction

Use the [complete corpus v1](https://gaslib.zib.de/data.html). The single nomination file from the minimal import corpus is insufficient. From the repository root, after complete retrieval with `./scripts/fetch_gaslib.sh GasLib-4197`, provide to `DAT` the path of `back/dat` and to `OUT` an existing directory outside the repository.

```sh
python3 -B scripts/r08-4197/test_structural.py "$DAT"
python3 -B scripts/r08-4197/test_nominations.py "$DAT"
python3 -B scripts/r08-4197/nominations.py "$DAT" > "$OUT/nominations.json"
(cd "$DAT/Nominations-4197-v1-20220119" && export LC_ALL=C && sha256sum *.scn | sha256sum)
```

The [reader](nominations.py) reconstructs the three cuts on the verified XML files from the [first audit](structural.py). It then re-reads the 1 020 flow rates for each nomination. The sign of these flow rates takes into account whether the entry or exit is defined. The SHA-256 fingerprint of the sorted manifest, including names, is `8f775c6815c628fd0cede884dff7e179f3f46e89bc3da6656fd1c18738b64f6a`. A partial or corrupted archive invalidates the record. The return code 0 indicates an audit completed. The list `not_excluded_by_bypass_cuts` is empty. A potential element in this list would still require hydraulic verification. The [tests](test_nominations.py) cover among others the case of an injection despite a positive volumetric sum. Attribution and license for GasLib in the [A/B sheet](README.md).
