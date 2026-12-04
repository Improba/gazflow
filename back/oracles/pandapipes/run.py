"""Convert an aligned neutral gas network to pandapipes v0.12.0."""

import json
import math

import pandapipes as pp
from pandapipes.constants import NORMAL_PRESSURE, NORMAL_TEMPERATURE, P_CONVERSION
from pandapipes.idx_node import PAMB
from pandapipes.properties.fluids import Fluid, FluidPropertyConstant

from oracle_io import cli, load_case, output


def run(case):
    if case["kind"] != "steady":
        raise ValueError("pandapipes adapter expects a steady case")
    return solve(case["input"])


def solve(inputs, active_devices=()):
    gas, closure, network = (inputs[name] for name in ("gas", "closure", "network"))
    if (gas["eos"] != "ideal"
            or closure["friction_law"] != "pandapipes_0_12_nikuradse_gas"
            or closure.get("convective_momentum", False)
            or any(n["elevation_m"] != 0 for n in network["nodes"])
            or network.get("gas_sources")):
        raise ValueError("unsupported case: expected horizontal components and aligned constant ideal gas closure")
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
        pp.create_ext_grid(net, junctions[node], p_bar=value / P_CONVERSION - NORMAL_PRESSURE, type="p")
    for node, value in injection.items():
        if value < 0:
            pp.create_sink(net, junctions[node], mdot_kg_per_s=-value)
        elif value > 0:
            pp.create_source(net, junctions[node], mdot_kg_per_s=value)
    branches = {}
    closed = set(boundaries.get("closed_elements", []))
    if not closed.issubset(edge["id"] for edge in network["edges"] if edge["kind"] == "valve"):
        raise ValueError("only a declared valve can be closed")
    for edge in network["edges"]:
        edge_id, kind = edge["id"], edge["kind"]
        start, end = junctions[edge["from"]], junctions[edge["to"]]
        if kind == "pipe" and edge["roughness_m"] > 0:
            index = pp.create_pipe_from_parameters(
                net, start, end, length_km=edge["length_m"] / 1000,
                diameter_m=edge["diameter_m"], k_mm=edge["roughness_m"] * 1000,
                sections=1, loss_coefficient=0, name=edge_id,
            )
            table = "res_pipe"
        elif kind in ("short_pipe", "valve", "resistor"):
            resistance = edge.get("resistance", {})
            if kind == "resistor" and resistance["model"] != "drag":
                raise ValueError("pandapipes supports only zeta resistance in this adapter")
            # A unit diameter is immaterial for the lossless connectors.
            index = pp.create_valve(
                net, start, end, diameter_m=resistance.get("diameter_m", 1.0),
                opened=edge_id not in closed, loss_coefficient=resistance.get("zeta", 0), name=edge_id,
            )
            table = "res_valve"
        else:
            raise ValueError(f"unsupported passive component {edge_id} ({kind})")
        branches[edge_id] = (table, index)
    for edge in active_devices:
        edge_id = edge["id"]
        start, end = junctions[edge["from"]], junctions[edge["to"]]
        if edge["kind"] == "compressorStation":
            index = pp.create_compressor(net, start, end, pressure_ratio=edge["pressure_ratio"], name=edge_id)
            table = "res_compressor"
        elif edge["kind"] == "controlValve":
            setpoint = edge["outlet_pressure_pa_abs"] / P_CONVERSION - NORMAL_PRESSURE
            index = pp.create_pressure_control(net, start, end, end, setpoint, name=edge_id)
            table = "res_press_control"
        else:
            raise ValueError(f"unsupported reference component {edge_id}")
        branches[edge_id] = (table, index)
    pp.pipeflow(net, mode="hydraulics", friction_model="nikuradse", use_numba=False, calc_compression_power=False,
                max_iter_hyd=100, tol_p=1e-10, tol_m=1e-10, tol_res=1e-10)
    if not net.converged:
        raise RuntimeError("pandapipes did not converge")
    if not all(math.isclose(float(p), NORMAL_PRESSURE, rel_tol=0, abs_tol=1e-12) for p in net._pit["node"][:, PAMB]):
        raise RuntimeError("the ambient pressure of the fixture differs from the declared converter")
    node_pressure = {name: (float(net.res_junction.at[index, "p_bar"]) + NORMAL_PRESSURE) * P_CONVERSION
                     for name, index in sorted(junctions.items())}
    edge_flow = {name: 0.0 if name in closed else float(net[table].at[index, "mdot_from_kg_per_s"])
                 for name, (table, index) in sorted(branches.items())}
    for name, value in node_pressure.items():
        if not (math.isfinite(value) and value > 0):
            raise RuntimeError(f"pandapipes did not return a positive finite pressure at {name}")
    for name, value in edge_flow.items():
        if not math.isfinite(value):
            raise RuntimeError(f"pandapipes did not return a finite flow at {name}")
    return {
        "nodes": {name: {"pressure_pa_abs": value} for name, value in node_pressure.items()},
        "edges": {name: {"mass_flow_kg_s": value} for name, value in edge_flow.items()},
    }


if __name__ == "__main__":
    args = cli()
    case, digest = load_case(args.case)
    results = run(case)
    command = f"back/oracles/run.sh pandapipes {case['id']} --generated-on {args.generated_on}"
    print(json.dumps(output(case, digest, "pandapipes", pp.__version__, args.generated_on, command, results), indent=2, allow_nan=False))
