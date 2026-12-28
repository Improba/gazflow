# GasLib turbocharger maps

The map takes the actual volumetric flow rate at suction Q₁ in m³/s and the speed n in tr/s. The GasLib polynomials use Q₁ in m³/s and 60n in tr/min. For head and efficiency, the nine coefficients are read by increasing speed within each increasing flow degree. The map head is converted from kJ/kg to J/kg. [Schmidt et al., §2.2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=12)

Speed is an unknown in the machine equations. The residue `TurboMap::head_residual` returns H_carte(Q₁,n) − H_requise in J/kg. The thermodynamic law computes H_requise at suction and discharge pressures. The map efficiency is used for power and discharge temperature. The residue transmits derivatives with respect to suction flow, speed, and required head. [Thermodynamic closure](04-stations.md) · [Map code](../../../back/crates/gazflow-core/src/elements/station/turbo.rs)

| Source of the limit | Pumping margin | Throttling margin |
|---|---|---|
| Quadratic head curve as a function of Q₁ | H_pompage(Q₁) − H_carte(Q₁,n), in J/kg | H_carte(Q₁,n) − H_étouffement(Q₁), in J/kg |
| Measured flow rate line as a function of n | Q₁ − Q_pompage(n), in m³/s | Q_étouffement(n) − Q₁, in m³/s |

Each margin is zero on its boundary and positive on the admissible side. Velocity margins amount to n − n_min and n_max − n, in tr/s. The adjusted curves from the file are continuously evaluated from the published coefficients. If a boundary adjustment is missing, the declared measurements of the pumping line or the `efficiencyOfChokeline` isoline are linearly interpolated between two velocities. The model rejects any request outside the sampled range or with missing or ambiguous curve data. Height and efficiency maps require bi-quadratic adjustments. The station control decides on the action to take when a margin is exceeded. [Curve and isoline format](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=13)

## GasLib-11 control point

At 5 200 tr/min and Q₁ = 4 m³/s, the independent polynomial calculation of `T_CS2_M4` yields H_carte = 39 220.17056 J/kg, η = 0,84043116736, a pumping margin of 21 098.03184 J/kg and a choking margin of 20 971.37296 J/kg. At this speed, the intersections of the curves with the velocity isoline bound the flow rate between 3,27625550 and 5,59566609 m³/s on the physical branch. The point satisfies both velocity margins. [GasLib-11 data](https://gaslib.zib.de/testData.html)

For pure methane drawn at 25 bar absolute and 300 K, the suction closure yields a discharge pressure of 3 226 574.514 Pa, 3 131 081.834 W at the shaft, and an outlet temperature of 322.0693 K by enthalpy balance (322.6620 K with the old closed form, see [04-stations](04-stations.md)). The test also verifies the residual derivative with respect to n, the four limit diagnostics, and interpolation between two measured velocities. Outside the envelope, the evaluation preserves signed margins, and the point verification names the limit as exceeded. [Independent thermodynamic calculation](04-stations.md#gaslib-11-control-point) · [Map and envelope tests](../../../back/crates/gazflow-core/tests/machine_turbo.rs)
