"""Convert an aligned neutral gas network to pandapipes v0.12.0."""

import json
import math

import pandapipes as pp
from pandapipes.constants import NORMAL_PRESSURE, NORMAL_TEMPERATURE, P_CONVERSION
from pandapipes.idx_node import PAMB
from pandapipes.properties.fluids import Fluid, FluidPropertyConstant

from oracle_io import cli, load_case, output


def run(case):
    inputs = case["input"]
    gas, closure, network = (inputs[name] for name in ("gas", "closure", "network"))
    if (case["kind"] != "steady" or gas["eos"] != "ideal"
            or closure["friction_law"] != "pandapipes_0_12_nikuradse_gas"
            or closure.get("convective_momentum", False)
            or any(n["elevation_m"] != 0 for n in network["nodes"])
            or any(e["kind"] != "pipe" or e["roughness_m"] <= 0 for e in network["edges"])
            or network.get("gas_sources")):
        raise ValueError("unsupported case: expected horizontal plain pipes and aligned constant ideal gas closure")
    temp = gas["temperature_k"]
    fluid = Fluid(
        "validation_ideal_gas", "gas",
        density=FluidPropertyConstant(NORMAL_PRESSURE * P_CONVERSION / (gas["specific_gas_constant_j_kg_k"] * NORMAL_TEMPERATURE)),
        viscosity=FluidPropertyConstant(gas["dynamic_viscosity_pa_s"]),
        compressibility=FluidPropertyConstant(1.0),
        der_compressibility=FluidPropertyConstant(0.0),
    )
    net = pp.create_empty_network(fluid=fluid)
    boundaries = inputs["boundary_conditions"]
    pressure = boundaries["pressure_pa_abs"]
    injection = boundaries["mass_injection_kg_s"]
    nominal = max(pressure.values()) / P_CONVERSION - NORMAL_PRESSURE
    junctions = {
        node["id"]: pp.create_junction(net, pn_bar=nominal, tfluid_k=temp, height_m=0, name=node["id"])
        for node in network["nodes"]
    }
    for node, value in pressure.items():
        pp.create_ext_grid(net, junctions[node], p_bar=value / P_CONVERSION - NORMAL_PRESSURE, t_k=temp, type="p")
    for node, value in injection.items():
        if value < 0:
            pp.create_sink(net, junctions[node], mdot_kg_per_s=-value)
        elif value > 0:
            pp.create_source(net, junctions[node], mdot_kg_per_s=value)
    pipes = {
        edge["id"]: pp.create_pipe_from_parameters(
            net, junctions[edge["from"]], junctions[edge["to"]], length_km=edge["length_m"] / 1000,
            diameter_m=edge["diameter_m"], k_mm=edge["roughness_m"] * 1000,
            sections=1, loss_coefficient=0, name=edge["id"],
        )
        for edge in network["edges"]
    }
    pp.pipeflow(net, mode="hydraulics", friction_model="nikuradse", use_numba=False,
                max_iter_hyd=25, tol_p=1e-10, tol_m=1e-10, tol_res=1e-10)
    if not net.converged:
        raise RuntimeError("pandapipes did not converge")
    if not all(math.isclose(float(p), NORMAL_PRESSURE, rel_tol=0, abs_tol=1e-12) for p in net._pit["node"][:, PAMB]):
        raise RuntimeError("the ambient pressure of the fixture differs from the declared converter")
    return {
        "nodes": {name: {"pressure_pa_abs": (float(net.res_junction.at[index, "p_bar"]) + NORMAL_PRESSURE) * P_CONVERSION}
                  for name, index in sorted(junctions.items())},
        "edges": {name: {"mass_flow_kg_s": float(net.res_pipe.at[index, "mdot_from_kg_per_s"])}
                  for name, index in sorted(pipes.items())},
    }


if __name__ == "__main__":
    args = cli()
    case, digest = load_case(args.case)
    results = run(case)
    command = f"back/oracles/run.sh pandapipes {case['id']} --generated-on {args.generated_on}"
    print(json.dumps(output(case, digest, "pandapipes", pp.__version__, args.generated_on, command, results), indent=2, allow_nan=False))
