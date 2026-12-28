# Six engineering decisions are subjected to testing.

[Additional tests of December 21](essais-reprise.md) · Restart, forecast, pressure, and transmission controls have been extended. The six partially implemented work packages and four replacement acceptance tests remain open.

**Balance report of December 21, 2026.** The six series have been executed. The results distinguish decisions that can be reproduced on a benchmark from those that remain risky in operation. The [23 use cases](parite-donnees-publiques.md) retain 22 reproducible reference cases. The six partially implemented work packages out of 54 and the four replacement acceptance tests remain open.

| Engineer's question | Result and proof | Decision threshold |
|---|---|---|
| 1. Should the setpoint be increased tomorrow? | [Three 48-hour programs on GasLib-582](../science/validation/planning/actif40/README.md) maintain service to 129 outlets and restore linepack. Two price increases save 75.48 € at fixed prices. With the two morning surcharges, the maintenance cost is reduced by 5.62 €. | If only the second morning is surcharged, abandoning the J2 increase saves 2.81 € compared to two price increases. Prices are fictitious, the schedule is known from the outset, and the gas is homogeneous. |
| 2. Can we trust the received alarm? | On the [time-stamped replay](../testing/surveillance40.md), the third-party meter and mirror enable receiving two out of four alerts within 67 s after the first relevant closure, i.e., 127 s after the interval start. Thirty unique messages are received in order. | One alert remains ambiguous. The detector abstains for 20 minutes out of 30. No false alarm occurs over 17 negative minutes, but two false alarms occur with a common bias during the counter-test. The forecast from the previous day fails against persistence. |
| 3. At what time should a peak be reduced? | The [tank connected to the pressure regulator](../science/validation/transient/manoeuvres40/README.md) reaches its limit around 5.56 s at 7 kg/s. Reduce the flow rate to 3 kg/s starting at 5 s, consuming 68 kg over 16 s. The regulator returns to pressure around 13.78 s. | The drop occurs after a propagation delay. The ideal benchmark checks three meshes and one reference based on characteristics. The new demand is lower than the previous one. |
| 4. Is the large network operable? | The [calculation on 4,197 nodes](../science/validation/transient/c05/echelle40/README.md) covers 4,466 links and 4,292 cells. Modified controls feed isolated sectors and reduce deviations from 59 to 39. | There remain 38 nodal ceilings and a flow rate limit failure. Even after modifying the 39 limits, two pressures drop below the minimum by 4 h 25. The scenario strict derivations remain incompatible. |
| 5. Can the hydrate diagnosis be extended? | [Two experimental series](../science/validation/hydrates-e08/validation40/README.md) provide 22 compatible points out of 22 in the domain. Six others are in excluded bands and nine are outside pressure limits. | The calculated dew point is too low by 4.11 and 4.43 K at two distinct points. Keep the provided dew point and retain both exclusions. |
| 6. Can a rupture be simulated? | The [branching prototype](../science/validation/transient/e06/rupture40/README.md) rejects 7.224 kg in 449.36 ms without friction and 5.112 kg with friction. On a [different benchmark, steel tube](../science/validation/transient/e06/detente/thermique40/README.md), the mean absolute error of 42 delays decreases from 0.994 to 0.352 ms. | The tube also recovers the 13 missing crossings. The perfect-gas prototype retains four false nitrogen passages. It misses one experiment from the two branches after reflection. The product still rejects the rupture. |

## Computation time and inventory control

The [135-node case with recharging](../science/validation/transient/b13/pointes/campagne/stock/grilles.md) takes 6.48 s on average for 24 h, including initialization and writing, on a refined mesh near slope changes. The stations are in derivation. The [fifteen-day](../science/validation/transient/b13/pointes/campagne/stock/quinzaine.md#open-the-fourteen-days-in-the-browser) run shows why all closures must be verified. The deficit reaches 26.1 t at day 8 and returns to 247 kg at day 9 in the corrected variant.

With compression on 582 nodes, each 48-h trajectory takes **176 to 187 s** for integration and writing only. The time step is 150 s. No comparable timing data from SIMONE allows for a performance ratio. Time spent on parameter search and re-reading are separate.

For the [4,197-node day case](../science/validation/transient/c05/echelle40/README.md), the modified calculation reaches 24 h in 263 s of integration. Pressures fall below minimums on 114 time steps and rise above upper limits on 98 of the 302 time steps. Mass balance closes with an inventory surplus of 316 tonnes. This case does not reproduce the initial state.

![Pressures outside limits and inventory for the 4,197-node case](../science/validation/transient/c05/echelle40/journee.svg)

![Pressure error after front arrival on the ten affected routes](../science/validation/transient/e06/detente/thermique40/pressions.svg)

The comparison above refers to the same nitrogen test for both models shown. A single temporal origin is used to align the curves. The average error after arrival decreases from 0.925 to 0.211 bar with the steel wall. The PT207 route degrades slightly. It remains to verify the transfer in another experiment.

[Scientific documentation](../science/README.md) · [Limits](../science/limitations.md) · [Acceptance tests and gaps by use case](ecarts-simone.md)
