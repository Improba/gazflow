"""Recompute the bounded WP certificate from the neutral SI input and exported solution."""

import argparse
import hashlib
import json
import math
from pathlib import Path


def verify(case, result):
    inputs = case["input"]
    network, gas, bounds = [inputs[k] for k in ("network", "gas", "boundary_conditions")]
    pressures = bounds["pressure_pa_abs"]
    injections = bounds["mass_injection_kg_s"]
    pressure_scale = inputs["gasmodels_scaling"]["pressure_pa"]
    flow_scale = inputs["gasmodels_scaling"]["mass_flow_kg_s"]
    c_squared = gas["specific_gas_constant_j_kg_k"] * gas["temperature_k"]
    # Ipopt's default dimensionless convergence tolerance, applied to each recorded term.
    tolerance = 1e-8
    errors = {}

    def check(family, key, error):
        if not math.isfinite(error) or abs(error) > tolerance:
            raise ValueError(f"{family}, {key}: scaled residual {error:.12g} > {tolerance:g}")
        errors[family] = max(errors.get(family, 0), abs(error))

    def limit(family, key, value, low, high, scale):
        check(family, key, max(low - value, value - high, 0) / scale)

    nodes = {n["id"]: n for n in network["nodes"]}
    edges = {e["id"]: e for e in network["edges"]}
    if nodes.keys() != result["nodes"].keys() or edges.keys() != result["edges"].keys():
        raise ValueError("solution does not preserve the complete topology")
    p = {i: row["pressure_pa_abs"] for i, row in result["nodes"].items()}
    q = {i: row["mass_flow_kg_s"] for i, row in result["edges"].items()}
    balances = {i: [] for i in nodes}
    for key, edge in edges.items():
        start, end = edge["from"], edge["to"]
        flow, p1, p2 = q[key], p[start], p[end]
        if not all(map(math.isfinite, (flow, p1, p2))):
            raise ValueError(f"nonfinite solution at {key}")
        balances[start].append(flow)
        balances[end].append(-flow)
        b = edge["flow_bounds_kg_s"]
        limit("edge_flow_bounds", key, flow, b["min"], b["max"], flow_scale)
        if edge["kind"] == "pipe":
            diameter = edge["diameter_m"]
            roughness = edge["roughness_m"]
            area = math.pi * diameter**2 / 4
            darcy = (-2 * math.log10(roughness / (3.7 * diameter))) ** -2
            drop = darcy * edge["length_m"] * c_squared * flow * abs(flow) / (diameter * area**2)
            check("pipe_weymouth", key, ((p1 - p2) * (p1 + p2) - drop) / pressure_scale**2)
            limit("pipe_pressure_bounds", key, max(p1, p2), 0, edge["pressure_max_pa_abs"], pressure_scale)
        elif edge["mode"] == "bypass":
            if not edge["declares_bypass"]:
                raise ValueError(f"undeclared bypass at {key}")
            check("bypass_pressure", key, (p1 - p2) / pressure_scale)
        else:
            limit("compression_direction", key, flow, 0, math.inf, flow_scale)
            limit("compression_inlet", key, p1, edge["inlet_min_pa_abs"], math.inf, pressure_scale)
            limit("compression_outlet", key, p2, 0, edge["outlet_max_pa_abs"], pressure_scale)
            limit("compression_rise", key, p2 - p1, 0, math.inf, pressure_scale)
            if "pressure_ratio" in edge:
                check("compression_ratio", key, (p2 - p1 * edge["pressure_ratio"]) / pressure_scale)
    pressure_injections = {}
    for key, node in nodes.items():
        injection = math.fsum(balances[key])
        b = node["pressure_bounds_pa_abs"]
        limit("node_pressure_bounds", key, p[key], b["min"], b["max"], pressure_scale)
        if key in pressures:
            check("imposed_pressure", key, (p[key] - pressures[key]) / pressure_scale)
            f = node["mass_flow_bounds_kg_s"]
            limit("pressure_boundary_rate_bounds", key, injection, f["min"], f["max"], flow_scale)
            pressure_injections[key] = injection
        else:
            check("fixed_mass_balance", key, (injection - injections.get(key, 0.0)) / flow_scale)
    return {"max_scaled_errors": errors, "pressure_boundary_injections_kg_s": pressure_injections}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", type=Path)
    parser.add_argument("oracle", type=Path)
    args = parser.parse_args()
    data = args.case.read_bytes()
    case, output = json.loads(data), json.loads(args.oracle.read_bytes())
    if output["case_id"] != case["id"] or output["provenance"]["input_sha256"] != hashlib.sha256(data).hexdigest():
        raise ValueError("oracle output does not match the case and input hash")
    print(json.dumps(verify(case, output["results"]), indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
