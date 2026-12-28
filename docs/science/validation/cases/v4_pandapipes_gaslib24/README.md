# GasLib-24 passive with pandapipes

The reference calculation retains the flows of `GasLib_24_scenario` except at `entry01`, where pressure is fixed at 40 bar absolute and flow is computed. The full model uses ideal compressors with a ratio of 1.03 and the regulator `CV01` with a downstream pressure of 35 bar absolute. The common datum of 200 m is shifted to zero for both solvers. [Public GasLib Files](https://gaslib.zib.de/testData.html) · [Method and Regeneration](../../../../../back/oracles/pandapipes/README.md)

| Component removed | Withdrawal added upstream (kg/s) | Outlet pressure imposed (bar abs.) |
| --- | ---: | ---: |
| `CS1` | 118.69287 | 41.02259 |
| `CS2` | 75.08176 | 37.99452 |
| `CS3` | 53.27621 | 38.23064 |
| `CV01` | 21.80556 | 35.00000 |

The reduced model retains 24 nodes, 19 pipes, the lossless connection `Conn01` and the resistance `re01` with `ζ = 5,40999984741211` and `D = 0,9 m`. The full-precision cut values are in [`reduction.json`](reduction.json). GazFlow and pandapipes satisfy the 45 comparisons, with maximum absolute differences of 0.039073 Pa and `1,57e-13 kg/s`.
