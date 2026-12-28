> English translation. [Original evidence file](criteria.md) preserved verbatim.

# C08 active · criteria fixed before rejection

The benchmark R10 features an inlet at 3 MPa absolute limited to 8 kg/s, a station without branching and commanded, and a horizontal pipe of 2,500 m. Delivery requires at least 3.3 MPa absolute. The source and delivery are both designated at the same useful flow rate. Only the source may exceed its designation at the fuel-calculated level, within an absolute limit of 8 kg/s. A strict test without this input must reject both configurations at 6 kg/s. No electrical compression.

Each configuration has a single reciprocating compressor with a displacement of 0.1 m³, speed from 1 to 8 s⁻¹, maximum compression ratio of 2 and adiabatic efficiency of 0.8. Both commands prescribe a discharge pressure. The constant thermal consumption rates are test data. Each motor has a declared maximum mechanical power of 10 MW. The isothermal ideal gas at 300 K uses R = 500 J/kg/K and cp = 1 750 J/kg/K.

| Machine | Discharge pressure (MPa abs.) | Thermal power (kW) | Fuel (kg/s) | Fixed cost (€/h) | Total cost (€/h) |
|---|---:|---:|---:|---:|---:|
| a | 3.5 | 1 000 | 0.02 | 12 | 62 |
| b | 3.6 | 2 000 | 0.04 | 15 | 115 |

The PCI is 50 MJ/kg and the fuel tariff is 0.05 €/kWh. The roughness is 0.0001 m. In turbulent flow, with S = πD²/4, the [independent calculation](reference.py) applies the following relations.

```text
λ = [−2 log10(0,0001 / (3,7 D))]⁻²
p_livraison² = p_refoulement² − λ L R T q² / (D S²)
q_source = q + puissance_thermique / PCI
```

D initially equals 0.20 m and increases to 0.22 m at year 5 for only reinforcement. The graph boundary neglects fuel and pressure. The common delivery grid in kg/s is 6, 6.54, 6.55, 6.6, 7, 7.7, 7.96, 7.98, and 8. Each available configuration must be tested at each flow rate if the cut is positive, and each decision must match the reference. A numerical failure does not constitute a physical rejection. The best service from this grid provides a lower bound.

| Case | Graph boundary (kg/s) | Best flow rate on grid at 0.20 m | At 0.22 m |
|---|---:|---:|---:|
| Nominal | 8 | 7.96 | 7.98 |
| Loss a | 8 | 7.96 | 7.96 |
| Loss b | 8 | 6.54 | 7.98 |
| Station loss | 0 | 0 | 0 |
| Pipe loss | 0 | 0 | 0 |
| Inlet loss | 0 | 0 | 0 |

At 0.20 m, only 'a' reaches the minimum pressure at 6,5474686243 kg/s. The pressures at 6.54 and 6.55 kg/s are 3,300,469.80050 Pa and 3,299,840.63146 Pa, respectively. At 0.22 m, both machines would provide sufficient pressure at 8 kg/s, but there would be a shortfall of 0.02 or 0.04 kg/s to cover the fuel.

The demand is 6 kg/s in year 0 and 7 kg/s in year 5, plus a 10% reserve for service control. The unmet flow interval is that of C08. For the pressure drop loss b in year 5, require [0, 0.46] before reinforcement and [0, 0] after. The three common cuts impose [7, 7] at the worst N-1 of the two variants. Compare costs in nominal terms for 100 h of exact demand without reserve at each horizon. Invest 4,000 € in year 5 only for reinforcement. At 10% discounting, require 13,340,59521518 € and 12,533,39749520 € respectively.

Maintain the tolerances C07/C08 of 10⁻⁸ kg/s, 0.01 Pa and 10⁻⁶ relative to replay. Check each accepted point against the reference at 0.01 Pa, 10⁻⁸ kg/s and 10⁻⁶ €/h. Require an actualized cost error below 0.01 €. Require a compression without recycling and the absence of violation of verification margins. Publish the commands and reasons for rejection.
