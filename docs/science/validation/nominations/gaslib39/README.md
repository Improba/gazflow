# R01 · The six input minima of GasLib-39

The [browser replay](../../../../../scripts/test-gaslib39-browser.cjs) imports the ten nominations and then reimports the last exported folder. The six minima retain their absolute Pa value and their interpretation in the [Annex Tables](../../../../architecture/import-tables.md#transferring-reviewed-minimum-pressures). This traceability check does not confirm the supplier's intent.

An explicit review at **0 barg** preserves the effective pressure boundary at the six inlet nodes, for the **ten nominations** of set `GasLib-39-v1-20231119`. The upstream nodes impose all **25 bar absolute**. The new facility boundary of 1.01325 bar absolute thus maintains at least **23.98675 bar** margin in any state that respects the nodal floor.

## Convention and origin

For regulators and compression stations, the schema documentation defines `pressureInMin` at the inlet of the facility and requires a value at least equal to 0 barg. The unit `barg` serves as default when the attribute is omitted. The six fields of the published network explicitly contain `value="0.0" unit="bar"`. Interpreting zero as relative is a consistent correction assumption aligned with the schema boundary and the GazFlow convention. The schema explicitly leaves the attribute present. No signed correction from the producer has been found in the consulted sources. [Gas.xsd](https://gaslib.zib.de/schema/Gas.xsd) · [Regulator Schema, p. 93](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=93) · [Compression Station Schema, p. 105](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=105)

The official repository now redirects to the **GasLibE-39** dataset. The producer states that the network and scenario data have been carried over under this new name. Tests use the bytes from version 20231119. The [download](../../../../testing/corpus/README.md#gaslib-39-boundary-zero-diagnosis) verifies the 2026 GasLibE-39 archive and exactly reconstructs the thirteen historical files, without any change to boundaries or flow rate values. The ZIP archive and extracted files have distinct fingerprints. To cite the dataset, follow the ZIB request and reference Felix Hennings' thesis. [Journal GasLib](https://gaslib.zib.de/) · [GasLibE-39 Repository](https://doi.org/10.5281/zenodo.22141135) · [Felix Hennings Thesis](https://doi.org/10.14279/depositonce-18303)

## Impact on the ten nominations

| Book | Upstream node | Published nodal minimum, bar absolute |
| --- | --- | ---: |
| `CS_NW` | `I_NW_2` | 25 |
| `CS_SE` | `I_SE_2` | 25 |
| `CV_E` | `I_E_2` | 25 |
| `CV_NE_1` | `I_NE_1` | 25 |
| `CV_NE_2` | `I_NE_3` | 25 |
| `CV_W` | `I_W_2` | 25 |

The ten files use the same seven boundary points: two inlets and five outlets. The 70 flow rates have a bound of `both` and follow the default unit of the scheme, thousand normal m³ per hour. No nomination file adds pressure. The upstream floor for the 60 nomination–work package pairs thus remains at 2,500,000 Pa if mathematically considering a zero bound, a missing bound, or the revised bound of 101,325 Pa. The named flow does not participate in this proof. More generally, a confirmed work package bound up to 2,500,000 Pa would be covered by the nodal floor in this network. A test with a fictitious nodal floor of 90,000 Pa correctly detects a difference when this coverage disappears. [Unit error in flows, p. 196](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=196)

This equivalence applies to pressure inequalities at external bridges in states that respect the network boundaries. The strict parser always rejects a zero absolute value. An existing Rust test already obtains ten imports from an explicit review, and the browser acceptance test rejects a review attached to the wrong fingerprint and then reloads the review. The Python audit independently verifies the effect on constraints, without hydraulic calculation or additional coordinate round-trip testing. [Rust Test GasLib-39](../../../../../back/crates/gazflow-io/tests/gaslib39_pressure.rs) · [Import diagnosis and acceptance](../../../../testing/corpus/README.md#gaslib-39-boundary-zero-diagnosis)

## Reproduction of the derived mode

From the root of the depot, enter `CORPUS` with the original file folder 20231119. The [reader](audit.py) requires the fingerprints of the topology, catalog, and manifest of the ten nominations. It publishes six opposing constraints and the accounts per nomination. The six [tests](test_audit.py) particularly control the rejection of a corrupted file and a nomination that would add a pressure bound.

```sh
a=docs/science/validation/nominations/gaslib39
python3 -B "$a/audit.py" "$CORPUS"
CORPUS="$CORPUS" python3 -B -m unittest discover -s "$a" -v
python3 -B "$a/audit.py" "$CORPUS" --emit-review > "$OUT/review.json"
```

The last command is optional. It generates the derived document `gazflow-gaslib-inlet-pressure-review/v1` by declaring the hypothesis `zero_gauge` for each facility, using an atmospheric reference of 101 325 Pa and the sources of the decision. To replay the hypothesis, attach this document as `inlet_pressure_review` together with the originals. Strict mode and traceability remain available. The directory `OUT` must exist. No file from the set is distributed with this audit.

SHA‑256 fingerprints of replay output

- Audit `fe968c022c299574071d91345c6cb61e7573ce7a481f510ec2f8fc4ad42a70ec`
- Review `baba7efc054c393839ad8028598c90a7513f9a8aaacc2754eb82ea85b10e1e86`.
