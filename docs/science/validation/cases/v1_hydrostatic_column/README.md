# Hydrostatic column

A horizontal pipe descends a height without flow. Equilibrium of an ideal gas at constant temperature gives p₂ = p₁ exp[−g(z₂−z₁)/(RₛT)]. Pressure is compared to 10⁻⁸ relative. The reference flow rate of zero is verified exactly. [Input](case.json) · [Analytical solution](oracle.json)

```sh
back/oracles/run.sh analytical v1_hydrostatic_column --generated-on 2026-12-04
```
