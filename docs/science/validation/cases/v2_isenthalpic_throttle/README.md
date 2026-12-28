# Isenthalpic expansion of methane and hydrogen

The adiabatic regulator receives a pure gas at 300 K and 6 MPa absolute. The downstream pressure is prescribed at 3 MPa. CoolProp HEOS 7.1.0 calculates the specific enthalpy at the inlet, then determines the downstream temperature via flash at fixed pressure and enthalpy. The specific enthalpies of both fluids maintain their own reference throughout each expansion.

| Gas | Downstream pressure (MPa abs) | Downstream temperature (K) | Variation (K) |
|---|---:|---:|---:|
| Methane | 3 | 287.477024 | −12.522976 |
| Hydrogen | 3 | 300.977813 | +0.977813 |
| Methane, constant pressure | 6 | 300.000000 | 0.000000 |

The convergence threshold between closures is set before comparison at 0.1 K on temperature variation, approximately one-tenth of the smallest non-zero effect in this test. At equal pressures, identity has its own threshold of 10⁻⁸ K. The energy balance closure in HEOS is better than 5 × 10⁻¹⁰ J/kg in all three cases. The output file fields separate downstream temperature, variation, and energy residual.

From the root of the deposit, these commands reproduce the calculation with pinned dependencies.

```bash
docker build -t gazflow-lv-coolprop:7.1.0 -f back/oracles/coolprop/Dockerfile back/oracles
back/oracles/run.sh coolprop v2_isenthalpic_throttle --generated-on 2026-12-04
```

[CoolProp state calculation API](https://coolprop.org/coolprop/LowLevelAPI.html)
