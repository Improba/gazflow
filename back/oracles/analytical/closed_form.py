"""Independent closed forms for explicitly identified stationary networks (SI)."""

import json
import math

from oracle_io import cli, load_case, output


def three_node_pandapipes_friction(edge, flow, viscosity):
    # pandapipes v0.12.0, derivative_toolbox.calc_lambda_nikuradse_comp_np.
    d = edge["diameter_m"]
    area = math.pi * d**2 / 4
    reynolds = abs(flow) * d / (viscosity * area)
    return 64 / reynolds + (2 * math.log10(d / edge["roughness_m"]) + 1.14) ** -2


def solve(case):
    data = case["input"]
    network, gas, closure = (data[key] for key in ("network", "gas", "closure"))
    pipes = {edge["id"]: edge for edge in network["edges"]}
    elevation = {node["id"]: node["elevation_m"] for node in network["nodes"]}
    boundary = data["boundary_conditions"]
    pressure = dict(boundary["pressure_pa_abs"])
    demand = {node: -value for node, value in boundary["mass_injection_kg_s"].items()}
    c2 = gas["specific_gas_constant_j_kg_k"] * gas["temperature_k"]
    law = closure["friction_law"]

    def resistance(edge, flow=None):
        diameter = edge["diameter_m"]
        area = math.pi * diameter**2 / 4
        if law == "darcy_constant":
            factor = closure["darcy_factor"]
        elif law == "laminar_64_re":
            reynolds = abs(flow) * diameter / (gas["dynamic_viscosity_pa_s"] * area)
            if not 0 < reynolds < 2000:
                raise ValueError(f"laminar case outside its regime: Re={reynolds}")
            factor = 64 / reynolds
        elif law == "pandapipes_0_12_nikuradse_gas":
            factor = three_node_pandapipes_friction(edge, flow, gas["dynamic_viscosity_pa_s"])
        else:
            raise ValueError(f"unknown closed form for friction law {law}")
        return factor * c2 * edge["length_m"] / (diameter * area**2)

    flows = {}

    def propagate(pipe_id, flow):
        edge = pipes[pipe_id]
        start, end = edge["from"], edge["to"]
        dz = elevation[end] - elevation[start]
        exponent = 2 * closure.get("gravity_m_s2", 0) * dz / c2
        factor = -math.expm1(-exponent) / exponent if exponent else 1
        drop = resistance(edge, flow) * flow * abs(flow)
        pressure[end] = math.sqrt(pressure[start] ** 2 * math.exp(-exponent) - factor * drop)
        flows[pipe_id] = flow

    def split(total, paths):
        conductance = [1 / math.sqrt(sum(resistance(pipes[e]) for e in p)) for p in paths]
        return [total * value / sum(conductance) for value in conductance]

    case_id = case["id"]
    if case_id in {"v1_horizontal", "v1_incline", "v1_laminar", "v4_gasmodels_horizontal"}:
        propagate("ab", demand["b"])
    elif case_id in {"v1_series", "v4_pandapipes_three_nodes"}:
        propagate("ab", demand.get("b", 0) + demand["c"])
        propagate("bc", demand["c"])
    elif case_id == "v1_parallel":
        first, second = split(demand["b"], [("ab",), ("other",)])
        propagate("ab", first)
        first_pressure = pressure["b"]
        propagate("other", second)
        if not math.isclose(pressure["b"], first_pressure, rel_tol=1e-14):
            raise ArithmeticError("parallel path pressures disagree")
    elif case_id == "v1_loop":
        direct, around = split(demand["c"], [("ac",), ("ab", "bc")])
        propagate("ac", direct)
        direct_pressure = pressure["c"]
        propagate("ab", around)
        propagate("bc", around)
        if not math.isclose(pressure["c"], direct_pressure, rel_tol=1e-14):
            raise ArithmeticError("loop path pressures disagree")
    elif case_id == "v1_hydrostatic_column":
        pressure["b"] = pressure["a"] * math.exp(
            -closure["gravity_m_s2"] * (elevation["b"] - elevation["a"]) / c2
        )
        flows["ab"] = 0.0
    elif case_id == "v1_equal_end_pressures":
        if pressure["a"] != pressure["b"] or elevation["a"] != elevation["b"]:
            raise ValueError("equal pressures and elevations required for this closed form")
        flows["ab"] = 0.0
    elif case_id == "v1_dead_end_open_valve":
        propagate("ab", demand["b"])
        pressure["valve_exit"] = pressure["b"]
        flows["isolation"] = 0.0
        propagate("bc", 0.0)
    elif case_id == "v1_zero_branch":
        propagate("ab", demand["b"])
        propagate("bc", 0)
    else:
        raise ValueError(f"unknown analytical topology {case_id}")

    return {
        "nodes": {name: {"pressure_pa_abs": value} for name, value in sorted(pressure.items())},
        "edges": {name: {"mass_flow_kg_s": value} for name, value in sorted(flows.items())},
    }


if __name__ == "__main__":
    args = cli()
    case, digest = load_case(args.case)
    command = f"back/oracles/run.sh analytical {case['id']} --generated-on {args.generated_on}"
    print(json.dumps(output(case, digest, "closed_form", "1", args.generated_on, command, solve(case)), indent=2, allow_nan=False))
