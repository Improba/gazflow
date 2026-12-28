# GasLib-40 passive with pandapipes

The reference calculation retains the withdrawals of `nomination_1`. The three sources impose their published absolute pressure bounds, 81.01325 bar, and pandapipes computes their injections. The six stations declare an internal bypass and are modeled without pressure rise. The converter replaces each station by the downstream oracle pressure and an upstream oracle withdrawal, taking into account the sign and already imposed conditions. [Public GasLib Files](https://gaslib.zib.de/testData.html) · [Method and Regeneration](../../../../../back/oracles/pandapipes/README.md)

| Node removed | Upstream cut withdrawal (kg/s) | Outlet pressure imposed (bar abs.) |
| --- | ---: | ---: |
| `compressorStation_1` | 46.77020 | 76.75471 |
| `compressorStation_2` | 16.35417 | 78.58817 |
| `compressorStation_3` | 65.04250 | 79.90056 |
| `compressorStation_4` | 161.24936 | 81.01325 |
| `compressorStation_5` | 150.49355 | 81.01325 |
| `compressorStation_6` | 129.81959 | 80.51594 |

Cuts 4 and 5 isolate their upstream sources, with the source pressure already prescribed. Cut 1 also replaces the initial withdrawal at `sink_25` by a pressure. [`reduction.json`](reduction.json) preserves control flows, including the cut withdrawals at both sources. The reduced model retains 40 nodes and 39 pipes. The 79 comparisons pass, with maximum absolute differences of 0.009962 Pa and `3,27e-13 kg/s`.

The downstream pressure of the ideal bypass may exceed the declared ceiling for compression stations. Here, the six downstream values exceed the field `pressureOutMax` by 71.01325 bar and remain within nodal bounds. The comparison focuses on passive components after removal of these stations. [Pfetsch et al., §2.3 on station operating modes](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=6)

The candidate at `source_1` alone at 65 bar absolute, while preserving nominal injections elsewhere, fails with ratio 1.03 and in bypass. In bypass at 65 bar, iteration 100 still has a residual of 1.029 and negative iterated pressures at `sink_12`, `sink_21`, and `sink_24`. The candidate in bypass at 75 bar remains unresolved. At 81.01325 bar, this candidate converges but exceeds the published bound at four nodes, including `source_2` at 81.74461 bar. Reproduce these three configurations by adding respectively `--diagnostic-source-pressure-pa 6500000`, `7500000`, or `8101325` to the converter command for size `40`. Add `--diagnostic-compressor-ratio 1.03` for the first bypass-free trial. Tolerances remain unchanged. The selected case modifies the conditions at the three sources and preserves the nominal withdrawals.
