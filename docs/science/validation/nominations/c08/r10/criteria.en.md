> English translation. [Original evidence file](criteria.md) preserved verbatim.

# R10 · Supplementary protocol before measurement

The [initial geometry](../cas-r10.json) remains unchanged. A distinct experiment requires 8 kg/s without reserve, with perfect methane at 288.15 K, an inlet pressure of 5 MPa absolute, an upper limit of 5.5 MPa absolute per pipe, and symmetric ceilings of 3 and 5 kg/s. No reinforcement is applied. The reference is the [independent calculation](reference.py).

Each combination of the two friction laws and the two delivery minima starts from the nominal value, then subtracts a and b respectively, based on the same geometry. Preserve the cuts, rejections, and reference cases. A cut must list exactly the remaining pipes in direct order. Verify 8, 5 and 3 kg/s respectively. For a U cut, the mesh decreases from U to U/40 in steps of U/40 and stops at the first verified point.

| Law | Absolute minimum (Pa) | Nominal | Without a | Without b |
| --- | ---: | ---: | ---: | ---: |
| Colebrook-White | 4 800 000 | 7.8 | 5 | 3 |
| Nikuradse | 4 800 000 | 8 | 5 | 3 |
| Colebrook-White | 4 999 000 | 0.8 | 0.5 | 0.3 |
| Nikuradse | 4 999 000 | 0.8 | 0.5 | 0.3 |

These expected values in kg/s are grid-based deliveries. The default Colebrook-White law must reject the nominal value at 8 kg/s due to a b flow excess of approximately 0,001174414 kg/s. In the Nikuradse rough regime, the losses at 3 and 5 are identical, and the delivery at 8 must increase to 4 800 000 Pa. At the upper pressure limit, both laws must reject 36 points per case for pressure, including the first nominal value under Colebrook-White for flow. Require both reasons in this case.

Check each pressure inversion attempt with tolerances C08 of 0.01 Pa and 10⁻⁸ kg/s. The relative rejection threshold remains at 10⁻⁶. A convergence failure, a missing attempt, or a different violation invalidates the proof. For reference cases, also verify conservation, remaining flow rates per component, margins, and the disappearance of the removed component. Compare the published deficits to [8 − U, 8 − delivery] and take the maximum of each bound for the worst-case scenario. No rejection reduces U.
