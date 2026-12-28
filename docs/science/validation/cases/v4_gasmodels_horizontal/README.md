# Feasibility of a horizontal pipe with GasModels.jl

The case imposes 5 MPa at the inlet and a 10 kg/s withdrawal at the outlet of a 20 km horizontal pipe. Both nodes have technical bounds of 3 to 6 MPa. The inlet production adjusts within its bounds of 0 to 40 kg/s. The adapter converts the neutral case into MatGas SI and preserves the same identifiers in the published result.

The WPGasModel formulation in GasModels.jl 0.13.4 enforces the nonlinear Weymouth relation with a constant Darcy factor. The pressure coefficient squared depends on the chosen isothermal speed of sound, with c² = RₛT. IPOPT must return a local solution and a feasible primal point for the adapter to publish values. A local solver failure leaves the case unresolved. [Feasibility formulation](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/prob/gf.jl) · [Pipe resistance calculation](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/core/data.jl)

The downstream pressure is 4 904 091,547203528 Pa under GasModels and 4 904 091,547203527 Pa using the analytical relation. The flow rate is 10 kg/s in both calculations. The relative threshold 10⁻⁶ controls the units and model closure for this case V4. [Input data](case.json) · [Output from GasModels](oracle.json) · [Analytical solution](analytic.json)

```sh
docker build --platform linux/amd64 -t gazflow-lv-gasmodels:0.13.4 -f back/oracles/gasmodels/Dockerfile back/oracles
back/oracles/run.sh gasmodels v4_gasmodels_horizontal --generated-on 2026-12-04
```
