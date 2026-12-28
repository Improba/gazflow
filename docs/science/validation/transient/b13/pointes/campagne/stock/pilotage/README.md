# Control of seven nights with comparable inventory levels.

Seven daily amplitudes bring the linepack to **no more than 346.416 kg above the initial inventory** at every midnight in the 900 s replay, with a threshold of 2,619 kg. The smallest nodal margin remains at **0.06745 bar**.

The [replay with identical amplitude](../README.md#seven-days-without-reinitialization) results in a deficit of 1,719 tonnes after seven days. This extension seeks an open-loop program with a common amplitude across the four controlled sources within a day, and a distinct amplitude from one day to the next. The criterion is a linepack at every midnight within a band of ±2,619 kg around the initial inventory. The same 99 demands, fixed pressure of 53 bar absolute, 29 branches, network, mesh, and tolerances apply over the seven consecutive days. The full state may evolve from one day to the next.

## Method

1. Add 2 kg/s to the four sources at the vertices of the first triangle, while keeping the remaining six unchanged. The difference in inventory at each midnight, divided by 2 kg/s, yields seven response coefficients.
2. Predict the response to a correction applied on day J using the same delayed sequence from J−1 days. The sum of the responses forms a triangular system, solved starting from the first midnight. This approximation is used solely to determine the amplitudes. Replay the full program and correct the observed residuals if necessary, using the same system.
3. Accept the first program that maintains the inventory band at each midnight and satisfies the admissibility checks. Verify the same program under an adaptive ceiling of 900 s, with identical amplitudes and tolerances. The maximum budget corresponds to one impulse, three shots, and one replay.

## Obtained program

| Day | Source vertex flow rate (kg/s) | Inventory at midnight minus initial value, 1,800 s (kg) | Inventory at midnight minus initial value, 900 s (kg) | Minimum margin at 900 s (bar) |
|---:|---:|---:|---:|---:|
| 1 | 23.188916442 | +0.000 | −7.578 | 0.24844 |
| 2 | 26.280280922 | −6.432 | −18.084 | 0.18771 |
| 3 | 27.902932512 | −41.154 | −47.755 | 0.13685 |
| 4 | 28.772504781 | −109.764 | −116.630 | 0.10226 |
| 5 | 29.240707291 | −194.515 | −201.902 | 0.08332 |
| 6 | 29.493531034 | −274.500 | −283.275 | 0.07303 |
| 7 | 29.630332171 | −338.198 | −346.416 | 0.06745 |

The impulse maintains a minimum margin of 0.15230 bar. The first shot leaves a deficit of 15,391 kg on the seventh night, compared to 1,719,014 kg in the repetition of an identical amplitude. The second shot maintains the inventory band at the seven midnight points. The 603 time steps of this calculation preserve positive margins and serve the 99 demands within the continuity envelope of the protocol. The replay at 900 s, with identical amplitudes, performs 900 steps. A margin of 0.06745 bar is observed at `source_3` at 2 h on the seventh day at both ceilings. The 900 s calculation maintains at least 1,983.633 kg/s at the ends of the facilities against the declared flow limits, and zero exceedance of the signaled limits at the bypass stations. The 99 demands represent 71,595.194 t delivered on each of the seven days. The signed balance at 168 h is +0,00000869 kg.

The maximum deviations between 1,800 and 900 s, at common hours across the seven days, reach 7.979 Pa, 0.001313 kg/s, and 11.652 kg. At 168 h on the 900 s grid, the pressure at `sink_95` has decreased by 5.117 bar from the initial equilibrium and the downstream flow at `pipe_140` has increased by 21.142 kg/s. This program restores global mass at each midnight over the calculated horizon. The hydraulic trajectory continues to evolve according to phase and day.

The CLI time steps for the impulse, first shot, second shot, and replay at 900 s are respectively 85.367 s, 91.917 s, 97.392 s, and 114.826 s. The four simulations and their checks took 391.976 s, starting from a previously computed fixed-amplitude replay. An independent re-read then takes 1.773 s.

[Amplitudes and results of the four simulations](pilotage.json) · [Balances, margins, and terminal states](controle-pilotage.json)

## Reproduction

After the [daily and seven-day simulations](../README.md#reproduction), execute the following commands in the same Docker environment.

```sh
support=/app/docs/science/validation/transient/b13/pointes/campagne/stock/pilotage
mkdir -p /stock/pilotage
python3 -B "$support/test_piloter.py"
python3 -B "$support/piloter.py" /cli /stock /stock/pilotage /cli/fast
python3 -B "$support/relire_pilotage.py" /cli /stock /stock/pilotage
```
