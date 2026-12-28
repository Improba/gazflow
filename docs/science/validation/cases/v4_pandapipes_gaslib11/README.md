# GasLib-11 passive with pandapipes

The reference calculation preserves the flow rates of `GasLib_11_scenario` except at `entry01`, where pressure is fixed at 60 bar absolute and flow is computed. Valve `V01_N01_N03` is fixed open. The full model uses two ideal compressors with a ratio of 1.03. [Public Files GasLib](https://gaslib.zib.de/testData.html) · [Method and Regeneration](../../../../../back/oracles/pandapipes/README.md)

| Node removed | Withdrawal added upstream (kg/s) | Outlet pressure imposed (bar abs.) |
| --- | ---: | ---: |
| `CS01_entry03_N01` | 34.88889 | 55.95211 |
| `CS02_N04_N05` | 43.61111 | 51.83349 |

The reduced model retains 11 nodes, eight pipes, and one open valve. The signed and full-precision cut values are in [`reduction.json`](reduction.json). GazFlow and pandapipes satisfy the 20 comparisons, with maximum absolute differences of 0.000303 Pa and `2,84e-12 kg/s`.
