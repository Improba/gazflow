# Validation L5c of complete GasLib networks

Feasibility comparison V4 preserves all pipes and stations. Simplified GasModels concern absolute pressures, network transfers, and network balances. Machine maps, shaft power, and fuel consumption are part of separate GazFlow envelope tests. [Lot plan L5c](../../../plans/plan-noyau-v2-lots.md)

## Selection of the adapter

GasModels.jl is pinned to version 0.13.4. Its native ZIP archive reader sets `directionality=2` and minimizes the compression report to 0 for the GasLib-40 and 135 file stations. In WPGasModel, this combination introduces a binary variable. On both archives, Ipopt signals `MOI.UnsupportedConstraint{VariableIndex, ZeroOne}` before computation. The two separately distributed MatGas examples, `gaslib-40-E.m` and `gaslib-135-F.m`, converge locally with a feasible primal point. They use their own flow rates, gas constants, and friction coefficients. [GasLib Reader](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/io/gaslib.jl) · [WPGasModel Constraints](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/form/wp.jl) · [Distributed Examples](https://github.com/lanl-ansi/GasModels.jl/tree/v0.13.4/examples/data/matgas)

The MatGas adapter builds a case from the three specified public files. It records their SHA-256 fingerprints, converts nomination pressures to absolute Pa using 101 325 Pa as the declared reference for `barg`, and takes the intersection of nodal and nomination bounds. Each of the four test datasets has a uniform elevation. Every conversion from normal volumetric flow to mass flow uses the common density at normal conditions explicitly given at all inlets of the instance. Injections at pressure-controlled nodes are calculated and checked against the interval published in the .net file. Their originally nominated values remain available in the case. [GasLib test datasets](https://gaslib.zib.de/testData.html) · [Pfetsch et al., §2.2 and §2.3](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=5)

The pipes use the isothermal Weymouth equation with ideal gas behavior, without convective or elevation terms. The product `Rₛ T` is fixed and the fully rough Darcy factor is computed via `1/[−2 log₁₀(ε/(3,7D))]²`. The native GasModels reader employs the natural logarithm in its friction adjustment and can take an average of several normal densities. The explicit adaptation eliminates these differences during conversion. An active ideal compressor imposes a positive flow rate and a pressure ratio within the range derived from suction and discharge bounds. The WP model in this comparison does not reproduce machine maps or fuel consumption. Its example file represents the absence of a power limit through the sentinel `1e100`. Explicitly declared internal by-passes can be modeled as connections with no loss and within the signed flow rate range published. An independent control recalculates in SI the pipe and continuity residuals, pressure and flow bounds, and the active station directions. [Weymouth Resistance in GasModels](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/core/data.jl) · [Test and Validator of the Oracle](../../../../back/oracles/gasmodels/)

## First modeling discrepancy on the by-pass

The reference GasLib model assigns equality of pressures to a compression group's by-pass and allows any signed flow rate within the declared range. In GasLib-135, the L4 pandapipes case, for example, yields −23,3096927 kg/s on `compressorStation_27` in the declared direction `sink_44` to `innode_23`. The gross limit is ±10 000 thousand m³ normal/h. A one-way valve in this by-pass would eliminate the observed transfer. Active compression is unidirectional in the WPGasModel formulation used here. [Case L4, signed cross-section data](../cases/v4_pandapipes_gaslib135/reduction.json) · [Pfetsch et al., §2.3, reference to (12)](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=6) · [Pfetsch et al., reversed arcs in bypass](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=16)

## Reference replays

In both cases, each inlet is fixed at its published upper bound of 8 101 325 Pa. The suction values of `nomination_1` are preserved. Inlet injections are computed within the limits defined by the .net file. All stations are retained in the network and placed in internal bypass mode. No CDF decisions are selected for these two studies. The synthetic ideal gas is defined by `Rₛ = p₀/(ρ₀ T₀)`, with a temperature of 288.15 K and a specific heat ratio of 1.3. Ambient conditions and PCI are bypassed. The suction and delivery bounds of an active station apply in compression mode. Node and pipe pressure limits remain controlled in bypass mode.

| Full set | GasModels based on SI control | GazFlow v2 at cold temperature, worst equation | Maximum absolute pressure deviation | Maximum absolute flow rate deviation |
| --- | --- | --- | ---: | ---: |
| [GasLib-40](v4_gasmodels_gaslib40/case.json), 40 nodes, 39 pipes, 6 stations | Feasible. Dimensionless Weymouth residual: 1.003e-9 | 5 iterations. Momentum quantity `pipe_18[1]`: −68 387.40 Pa², or 1.042e−9 after normalization. Relative balance: 5.72e−17 | 0,007533 Pa at `sink_12` | 2.50e-7 kg/s on `pipe_27` |
| [GasLib-135](v4_gasmodels_gaslib135/case.json), 135 nodes, 141 pipes, 29 stations | Feasible. Dimensionless Weymouth residual: 7.78e-14 | 8 iterations. Momentum quantity `pipe_28[1]`: +0.348297 Pa², or 5.307e−15 after normalization. Relative balance: 1.04e−16 | 1,17e-7 Pa at `sink_48` | 5.89e-10 kg/s on `pipe_7` |

The momentum residuals in Pa² are normalized by the square of the reference pressure.

On GasLib-40, the minimum pressure is 2 559 539.60 Pa and the injections from sources 1 to 3 are 162.522943, 150.490142, and 161.257749 kg/s. On GasLib-135, the minimum pressure is 5 809 059.34 Pa and the injections from sources 1 to 6 are 120.799531, 123.825869, 70.152060, 51.179588, 198.736678, and 298.806275 kg/s. Five stations of GasLib-135 are traversed in reverse direction. Station 27 gives −23,31983187 kg/s in its declared direction. Comparisons are performed on all pressures and all flow rates, with a relative tolerance of 0.1% and a minimum flow rate threshold of 1e-9 kg/s.

The distinct candidate that sets only `source_1` to 6,500,000 Pa, maintains the nominal flows at all other boundaries, and commands all compression stations under ideal operation without power limits, yields `LOCALLY_INFEASIBLE` at 40 and 135. This Ipopt status does not provide a global certificate. This candidate is reproducible by selecting `--anchor source_1=6500000` without the `--bypass` option.

## Regeneration

The archives and fingerprints of the three .net/.cs/.scn files originate from the public GasLib datasets. The constructor receives the directory where the files are stored under the names `GasLib-N.net`, `GasLib-N.cs`, and `GasLib-N.scn`. The reference package reuses the pinned Julia container, including the correction of SI export for flow rates of `short_pipe`. The amplitude per unit was previously returned in raw form by the upstream SI converter for this type. On GasLib-40, station 2 was exported to 0,0817708333 instead of 16,3541666667 kg/s. The independent SI balance directly detects this discrepancy by a factor of 200.

```bash
docker build --tag gazflow-lv-gasmodels:0.13.4 \
  --file back/oracles/gasmodels/Dockerfile back/oracles
for size in 40 135; do
  stations=6
  sources=3
  if [[ "$size" == 135 ]]; then stations=29; sources=6; fi
  args=()
  for ((i=1; i<=stations; i++)); do args+=(--bypass "compressorStation_$i"); done
  for ((i=1; i<=sources; i++)); do args+=(--anchor "source_$i=8101325"); done
  id="v4_gasmodels_gaslib$size"
  output="docs/science/validation/stations/$id"
  python3 back/oracles/gasmodels/prepare_gaslib.py back/dat "$size" \
    "${args[@]}" --temperature-k 288.15 --cp-over-cv 1.3 > "$output/case.json"
  back/oracles/run.sh gasmodels "$id" --generated-on 2026-12-04 > "$output/oracle.json"
  python3 back/oracles/gasmodels/verify_stationary.py "$output/case.json" "$output/oracle.json"
done
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test l5c_gaslib
```
