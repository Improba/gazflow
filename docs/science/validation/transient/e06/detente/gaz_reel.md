# First passage of nitrogen expansion in a tube

**Spatial limit.** The [comparison with eleven more distant sensors](trajet/README.md) reveals four anticipated drops before the end of the window, which are absent in the measurements.

At 5.13 MPa absolute and 10 °C, a real gas law brings the calculated times closer to the observed values. **The absolute mean difference between calculated and measured delays decreases from 95.7 µs for ideal gas to 39.5 µs with Peng-Robinson and to 19.6 µs with HEOS.** This refers to the delay between PT201 and PT205 across five levels of a single expansion. The five observations are correlated. The result neither measures computation time nor network engine performance.

<!-- chiffres:azote -->
| Drop from initial pressure (bar) | Measured delay (µs) | Ideal gas error (µs) | Peng-Robinson error (µs) | HEOS error (µs) |
|---:|---:|---:|---:|---:|
| 2 | 2105.2 | +64.7 | +22.0 | +5.2 |
| 5 | 2227.8 | +68.8 | +23.9 | +6.4 |
| 10 | 2477.3 | +88.3 | +37.7 | +18.8 |
| 15 | 2835.9 | +113.4 | +52.5 | +31.3 |
| 20 | 3402.8 | +143.3 | +61.6 | +36.4 |
<!-- fin:azote -->

The signed error is the calculated delay minus the observed delay between two sensors separated by 0.719 m. For the derived velocity from the five sensors using regression of date on distance, the mean absolute errors are respectively 9.08, 3.39, and 1.24 m/s. All velocities remain within the sensitivity ranges published in the initial GazFlow calculation. These ranges are not confidence intervals and do not allow differentiation among the three laws.

## Assumptions and scope

The [ideal reference case](README.md) and the [25 derived expansions from SINTEF test 11](confrontation.json) define the inputs. Authors, license, positions, and uncertainties are detailed in the [initial protocol](protocole.en.md) and the [measurement sheet](README.md). The test is exploratory and was defined after reviewing ideal gas discrepancies. The five levels, positions, and two initial pressure hypotheses remain unchanged. A +1 bar offset brings the mean errors down to 75.4, 18.2, and 6.5 µs. This variant tests sensitivity to pressure convention. The retained convention remains 5.13 MPa absolute.

The [Munkejord et al. method, equation 3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=16) provides the propagation speed of a pressure level along an isentrope. At the local sound speed c(p), the integral of 1/(ρ c) between p and the initial pressure is subtracted. The publication uses Peng-Robinson for nitrogen. The [reference law of Span and al. for nitrogen in CoolProp](https://coolprop.org/fluid_properties/fluids/Nitrogen.html) is added. Sensor implementations and treatments may differ from the original paper. No parameters are tuned to observed times.

The calculation assumes a centered expansion, a straight pipe, an instantaneous opening, no friction, and no heat exchange. All integrated states remain above nitrogen's critical temperature. At 5.13 MPa, the propagation speed vanishes at approximately 1.397 MPa for HEOS versus 1.432 MPa for an ideal gas. At this boundary, the gas velocity reaches the local sound speed. **The sonic regime remains outside the network driver domain.** Reflection waves, time-dependent leakage flow, two-phase mixing, and mechanical failure are outside the scope of this comparison. The R21 application rejection remains in effect.

## Independent replay of the core

The [calculation](gaz_reel.py) reads the files in this directory without modifying them. In an isolated Python 3.12 environment with CoolProp 8.1.0, run the following commands from this directory. This dependency pertains to this experiment only. It does not modify the version of the lot L2 oracle.

```bash
set -eu
out=$(mktemp)
python3 -B gaz_reel.py > "$out"
cmp gaz_reel.json "$out"
python3 -B verifier_gaz_reel.py
```

The [report](gaz_reel.json) contains the velocities, sensor time delays, quadrature errors, and the two initial pressures. The [tests](verifier_gaz_reel.py) also perform a density integration. The calculation compares 64 and 128 Simpson subdivisions in pressure. The maximum error is below 0,00000005 m/s at thresholds and below 0.09 Pa at sonic pressure. The ten perfect gas velocity values coincide with the analytical solution within 0.000001 m/s. A second numerical path reverses entropy to temperature at fixed density and integrates c/ρ in density using Gauss-Legendre. It recovers velocities at twenty real gas points within 0.0001 m/s and the sonic condition for the four cases. Both paths follow the same thermodynamic laws.
