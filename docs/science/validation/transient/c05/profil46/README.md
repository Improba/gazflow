# Cost of the pilot day on 4,197 nodes

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

Transport occupies **75.38 %** of the 183.30 s integration duration. Mixing at nodes and parcel movement together account for 66.86 % of the day. All 20 rejections originate from mode changes. Their attempts cumulate to **8.62 s**, i.e., 4.71 % of the integration. Accepted restarts are counted separately.

| Operation | Calls | Total (s) | Among rejections (s) |
|---|---:|---:|---:|
| Attempts | 345 | 181.11 | 8.62 |
| Transport | 345 | 138.18 | 5.98 |
| Node mixing | 58 142 | 79.28 | 3.35 |
| Linear solutions for mixing | 639 562 | 12.15 | 0.51 |
| Numerical factorizations for mixing | 995 | 0.21 | 0.01 |
| Movement of parcels | 57 147 | 43.28 | 1.77 |
| Hydraulic Newton | 670 | 20.41 | 1.15 |
| Newton assemblies | 4 867 | 8.82 | 0.54 |
| Numerical factorizations for Newton | 2 695 | 8.50 | 0.44 |
| Linear solutions for Newton | 2 695 | 0.65 | 0.03 |

The lines overlap. Mixing includes eleven linear solutions per call and reuses factors for fixed flows. The 670 Newton calls include assembly, factorization, and hydraulic solution steps. Rejection durations measure the work performed, without implying potential gains.

The instrumented calculation reuses the [ordered column path](../colonnes45/README.md) and the [pilotage](../pilotage42/README.md) of the modified network. The 325 end-of-step points and the public fingerprint match. The original 39 exceptions remain. This single measurement under Docker with two shared CPUs is used to select operations for optimization. Load and sensors influence execution times.

[Report by category](rapport.json) · [Reproduction and scope of timers](reproduction.md)
