"""Generate an explicit WP feasibility case from a pinned, horizontal GasLib ZIP triple."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import xml.etree.ElementTree as ET

# GasLib normal-state convention documented in Pfetsch et al., §2.
P_NORMAL = 101_325.0
T_NORMAL = 273.15
UNITS = {"m": 1.0, "km": 1000.0, "mm": 0.001, "kg_per_m_cube": 1.0}
NODE_KINDS = {"source": "entry", "sink": "exit", "innode": "interior"}


def load(path):
    data = path.read_bytes()
    root = ET.fromstring(data)
    for element in root.iter():
        element.tag = element.tag.rsplit("}", 1)[-1]
    return root, hashlib.sha256(data).hexdigest()


def pressure(element):
    value, unit = float(element.attrib["value"]), element.attrib["unit"]
    if unit == "barg":
        return value * 100_000.0 + P_NORMAL
    if unit in {"bar", "bara"}:
        return value * 100_000.0
    raise ValueError(f"unhandled pressure unit {unit}")


def quantity(parent, child):
    element = parent.find(child)
    return float(element.attrib["value"]) * UNITS[element.attrib["unit"]]


def mass(element, density):
    if element.attrib["unit"] != "1000m_cube_per_hour":
        raise ValueError(f"unhandled normal flow unit {element.attrib['unit']}")
    return float(element.attrib["value"]) * density / 3.6


def bounds(item, field, convert):
    values = {}
    for value in item.findall(field):
        key = value.attrib["bound"]
        for side in ("lower", "upper") if key == "both" else (key,):
            if side in values:
                raise ValueError(f"duplicate {field} bound {side} on {item.attrib['id']}")
            values[side] = convert(value)
    return values


def build(dat, size, anchor_pressures, bypass, gas_temperature, exponent):
    filenames = [f"GasLib-{size}.{ext}" for ext in ("net", "cs", "scn")]
    (net, net_hash), (catalog, cs_hash), (scn, scn_hash) = [load(dat / name) for name in filenames]
    source_sha = dict(zip(filenames, (net_hash, cs_hash, scn_hash), strict=True))
    (scenario,) = scn.findall("scenario")
    all_nodes = list(net.find("nodes"))
    (density,) = {quantity(node, "normDensity") for node in all_nodes if node.tag == "source"}
    (datum,) = {quantity(node, "height") for node in all_nodes}
    nominations = {item.attrib["id"]: item for item in scenario.findall("node")}
    if len(nominations) != len(scenario.findall("node")):
        raise ValueError("duplicate nomination node")
    if set(nominations) != {node.attrib["id"] for node in all_nodes if node.tag != "innode"}:
        raise ValueError("nomination endpoints do not match topology")
    nodes, injections = {}, {}
    for item in all_nodes:
        key, kind = item.attrib["id"], NODE_KINDS[item.tag]
        lo = pressure(item.find("pressureMin"))
        hi = pressure(item.find("pressureMax"))
        entry = {"id": key, "kind": kind, "elevation_m": datum}
        if kind != "interior":
            nomination = nominations[key]
            if nomination.attrib["type"] != kind:
                raise ValueError(f"incompatible nomination node type {key}")
            p = bounds(nomination, "pressure", pressure)
            lo, hi = max(lo, p.get("lower", lo)), min(hi, p.get("upper", hi))
            flow = bounds(nomination, "flow", lambda v: mass(v, density))
            if flow["lower"] != flow["upper"]:
                raise ValueError(f"scenario does not prescribe a single flow at {key}")
            injections[key] = flow["lower"] * (1 if kind == "entry" else -1)
            if kind == "entry":
                entry["mass_flow_bounds_kg_s"] = {
                    "min": mass(item.find("flowMin"), density),
                    "max": mass(item.find("flowMax"), density),
                }
        if not 0 < lo <= hi or key in nodes:
            raise ValueError(f"invalid node {key}")
        entry["pressure_bounds_pa_abs"] = {"min": lo, "max": hi}
        nodes[key] = entry
    edges = {}
    for item in net.find("connections"):
        edge = {k: item.attrib[k] for k in ("id", "from", "to")}
        key, start, end = [edge[k] for k in ("id", "from", "to")]
        if key in edges or start not in nodes or end not in nodes:
            raise ValueError(f"invalid connection {edge}")
        edge["flow_bounds_kg_s"] = {
            "min": mass(item.find("flowMin"), density),
            "max": mass(item.find("flowMax"), density),
        }
        if item.tag == "pipe":
            edge.update(kind="pipe", length_m=quantity(item, "length"),
                        diameter_m=quantity(item, "diameter"), roughness_m=quantity(item, "roughness"),
                        pressure_max_pa_abs=pressure(item.find("pressureMax")))
        elif item.tag == "compressorStation":
            if catalog.find(f"compressorStation[@id='{key}']") is None:
                raise ValueError(f"no station equipment for {key}")
            declares_bypass = item.get("internalBypassRequired") == "1"
            fixed_bypass = key in bypass
            if fixed_bypass and not declares_bypass:
                raise ValueError(f"no declared internal bypass for {key}")
            edge.update(kind="compressor_station", mode="bypass" if fixed_bypass else "compression",
                        inlet_min_pa_abs=pressure(item.find("pressureInMin")),
                        outlet_max_pa_abs=pressure(item.find("pressureOutMax")),
                        declares_bypass=declares_bypass)
        else:
            raise ValueError(f"unsupported GasLib connection {key}, {item.tag}")
        edges[key] = edge
    if set(bypass) - edges.keys():
        raise ValueError(f"incorrect bypass selector(s): {set(bypass) - edges.keys()}")
    pressures = {}
    for key, value in anchor_pressures.items():
        b = nodes[key]["pressure_bounds_pa_abs"]
        if nodes[key]["kind"] != "entry" or not b["min"] <= value <= b["max"]:
            raise ValueError(f"invalid pressure boundary {key} {value}")
        pressures[key] = value
    if not pressures:
        raise ValueError("a pressure boundary must be provided")
    closure = {"friction_law": "nikuradse", "convective_momentum": False}
    gas = {"eos": "ideal", "specific_gas_constant_j_kg_k": P_NORMAL / (density * T_NORMAL),
           "normal_density_kg_m3": density, "temperature_k": gas_temperature, "cp_over_cv": exponent}
    comparisons = [
        {"path": f"/{group}/{key}/{field}", "absolute_tolerance": absolute, "relative_tolerance": 0.001}
        for group, records, field, absolute in (("nodes", nodes, "pressure_pa_abs", 0.0),
                                                ("edges", edges, "mass_flow_kg_s", 1e-9))
        for key in sorted(records)
    ]
    return {
        "schema": "validation-case/v1", "id": f"v4_gasmodels_gaslib{size}",
        "level": "V4", "kind": "feasibility",
        "input": {
            "network": {"nodes": [nodes[k] for k in sorted(nodes)], "edges": [edges[k] for k in sorted(edges)]},
            "gas": gas, "closure": closure,
            "gaslib": {"size": size, "nomination": scenario.attrib["id"], "source_sha256": source_sha,
                       "nominated_injection_at_pressure_nodes_kg_s": {k: injections[k] for k in pressures}},
            "boundary_conditions": {"pressure_pa_abs": pressures,
                                    "mass_injection_kg_s": {k: v for k, v in injections.items() if k not in pressures}},
            "gasmodels_scaling": {"pressure_pa": 8e6, "length_m": 5e3, "mass_flow_kg_s": 200.0},
        },
        "comparisons": comparisons,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dat", type=Path)
    parser.add_argument("size", type=int, choices=(40, 135))
    parser.add_argument("--anchor", action="append", required=True, metavar="NODE=PA")
    parser.add_argument("--bypass", action="append", default=[])
    parser.add_argument("--temperature-k", type=float, required=True)
    parser.add_argument("--cp-over-cv", type=float, required=True)
    args = parser.parse_args()
    anchors = {}
    for item in args.anchor:
        key, value = item.split("=", 1)
        if key in anchors:
            raise ValueError(f"duplicate pressure boundary {key}")
        anchors[key] = float(value)
    if not (math.isfinite(args.temperature_k) and args.temperature_k > 0
            and math.isfinite(args.cp_over_cv) and args.cp_over_cv > 1):
        raise ValueError("invalid isothermal gas inputs")
    case = build(args.dat, args.size, anchors, args.bypass, args.temperature_k, args.cp_over_cv)
    print(json.dumps(case, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
