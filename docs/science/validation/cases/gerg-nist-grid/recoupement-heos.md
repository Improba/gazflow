# GERG and CoolProp HEOS interoperability

On the 294 grid states, the free pressure-temperature flash from CoolProp 7.1.0 provides 252 states. For each, the table gives the maximal deviation from the NIST reference for batch L2. Errors are relative to the NIST value, except for Joule-Thomson, where an absolute difference avoids division by a value near an inversion point. The tool also compares the mass density derivatives, the isentropic index, and the constant-volume heat capacity. The adjacent JSON preserves for each maximum the point, the two values, and the deviation. The conventional origin of enthalpy depends on the model.

| Composition | Successful flashes | Z, % | ρ, % | cₚ, % | c, % | μⱼₜ, K/MPa |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Pure methane | 42/42 | 0.02894 | 0.03061 | 0.19985 | 0.11644 | 0.01180 |
| Gas H, NIST 1 | 42/42 | 0.02454 | 0.02662 | 0.23739 | 0.11509 | 0.01308 |
| Gas B, GU1 | 42/42 | 0.02208 | 0.02376 | 0.13304 | 0.08943 | 0.00882 |
| 10% H₂ in CH₄ | 42/42 | 0.10667 | 0.10899 | 0.27407 | 0.03177 | 0.00662 |
| 20% H₂ in CH₄ | 42/42 | 0.11121 | 0.11350 | 0.26479 | 0.04699 | 0.01042 |
| 50% H₂ in CH₄ | 0/42 | unavailable | unavailable | unavailable | unavailable | unavailable |
| Pure hydrogen | 42/42 | 0.04181 | 0.04179 | 0.20009 | 0.05204 | 0.01870 |

GERG-2008 serves as reference for the single-phase core calculation. HEOS uses its own fluid equations and binary parameters. These models can still produce discrepancies even for a pure substance. A relative threshold of 10⁻⁶ applies to the comparison with the NIST GERG program. [NIST GERG-2008, pinned revision](https://github.com/usnistgov/AGA8/blob/3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce/AGA8CODE/C/GERG2008.cpp) · [CoolProp mixture models](https://coolprop.org/fluid_properties/Mixtures.html) · [Hydrogen in CoolProp](https://coolprop.org/fluid_properties/fluids/Hydrogen.html)

## Equimolar mixture diagnosis

At 250 K and 100 000 Pa, the free flash fails during the density search for an intermediate composition. The 42 failures of the equimolar mixture remain in the report. Two additional calculations allow characterizing the gaseous branch at this single point.

| Verification at 250 K | Result |
| --- | ---: |
| NIST GERG, volumetric density | 0,434644652192 kg/m³ |
| HEOS, gas branch explicitly set at 100 000 Pa | 0,434644256393 kg/m³ |
| HEOS, pressure evaluated at mass density NIST | 100 000.091010 Pa |
| HEOS, isothermal derivative of p with respect to ρ on the gas branch | 229 940.06 Pa·m³/kg |
| HEOS, constant-volume specific heat capacity on this branch | 2 545.88 J/(kg·K) |

The NIST program uses `DensityGERG(0)`. The comparison is performed on the homogeneous solution, without phase boundary determination. For the HEOS diagnosis, imposing the phase short-circuits the search for stability of the free flash. Positive isothermal slope and positive specific heat capacity establish local stability conditions. Global equilibrium and independent phase validation at 50% H₂ remain open. [Flash from CoolProp 7.1.0](https://github.com/CoolProp/CoolProp/blob/v7.1.0/src/Backends/Helmholtz/FlashRoutines.cpp)

## Reproduction

With the CoolProp 7.1.0 image built by the LV work package, from the root of the repository:

```sh
docker run --rm --network none --entrypoint python -v "$PWD:/src:ro" gazflow-lv-coolprop:7.1.0 /src/back/oracles/nist-gerg/compare_heos.py /src/docs/science/validation/cases/gerg-nist-grid
```
