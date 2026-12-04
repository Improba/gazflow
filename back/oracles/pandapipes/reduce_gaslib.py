"""Build the four passive V4 fixtures from explicitly pinned GasLib test instances."""

import argparse
import datetime
import hashlib
import math
from pathlib import Path
import xml.etree.ElementTree as ET

import pandapipes as pp

from oracle_io import output, write_json
from run import run, solve

TEST_NETWORK_SIZES = (11, 24, 40, 135)
SINGLE_PRESSURE_PA = {11: 6e6, 24: 4e6}
DENSITY_KG_M3 = 0.785
STANDARD_TEMPERATURE_K = 273.15
STANDARD_PRESSURE_PA = 101325
# The synthetic ideal gas matches the common source normal density at the GasLib normal state.
GAS = {
    "eos": "ideal",
    "temperature_k": 288.15,
    "specific_gas_constant_j_kg_k": STANDARD_PRESSURE_PA / (DENSITY_KG_M3 * STANDARD_TEMPERATURE_K),
    "dynamic_viscosity_pa_s": 1e-5,
}
CLOSURE = {"friction_law": "pandapipes_0_12_nikuradse_gas", "convective_momentum": False}
UNITS = {"m": 1.0, "km": 1000.0, "mm": 0.001, "bar": 1e5,
         "kg_per_m_cube": 1.0, "1000m_cube_per_hour": 1000.0 / 3600.0 * DENSITY_KG_M3}


def load_xml(folder, name, checksums):
    data = (folder / name).read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != checksums[name]:
        raise ValueError(f"unexpected GasLib revision in {name}: {digest}")
    root = ET.fromstring(data)
    for element in root.iter():
        element.tag = element.tag.rsplit("}", 1)[-1]
    return root


def quantity(element, name):
    field = element.find(name)
    unit = field.get("unit", "bar")  # The source's active pressure bounds can omit the default bar unit.
    return float(field.attrib["value"]) * UNITS[unit]


def read_nomination(scenario, nodes):
    injection = {}
    for item in scenario.findall("node"):
        name, kind = item.attrib["id"], item.attrib["type"]
        if name in injection or kind != nodes[name]["kind"]:
            raise ValueError(f"incompatible nomination boundary {name}")
        bounds = {}
        for flow in item.findall("flow"):
            value = float(flow.attrib["value"]) * UNITS[flow.attrib["unit"]]
            for key in ("lower", "upper") if flow.attrib["bound"] == "both" else (flow.attrib["bound"],):
                if key in bounds:
                    raise ValueError(f"duplicate nomination bound {name}:{key}")
                bounds[key] = value
        if bounds["lower"] != bounds["upper"]:
            raise ValueError(f"nomination does not prescribe a single flow at {name}")
        injection[name] = bounds["lower"] * (1 if kind == "entry" else -1)
    if set(injection) != {name for name, node in nodes.items() if node["kind"] != "interior"}:
        raise ValueError("nomination does not cover exactly the GasLib boundary nodes")
    return injection


def parse_network(root):
    nodes = {}
    heights = set()
    for item in root.find("nodes"):
        name = item.attrib["id"]
        kind = {"source": "entry", "sink": "exit", "innode": "interior"}[item.tag]
        if name in nodes:
            raise ValueError(f"duplicate GasLib node {name}")
        heights.add(quantity(item, "height"))
        if kind == "entry" and quantity(item, "normDensity") != DENSITY_KG_M3:
            raise ValueError(f"unexpected source normal density at {name}")
        nodes[name] = {"id": name, "kind": kind, "elevation_m": 0,
                       "pressure_bounds_pa_abs": {"min": quantity(item, "pressureMin"),
                                                  "max": quantity(item, "pressureMax")}}
    if len(heights) != 1:
        raise ValueError("horizontal benchmark requires a common altitude datum")
    passive, active = [], []
    seen = set()
    for item in root.find("connections"):
        edge = {key: item.attrib[key] for key in ("id", "from", "to")}
        if edge["id"] in seen or any(edge[key] not in nodes for key in ("from", "to")):
            raise ValueError(f"invalid GasLib connection {edge}")
        seen.add(edge["id"])
        edge["kind"] = item.tag
        if item.tag == "pipe":
            edge.update(length_m=quantity(item, "length"), diameter_m=quantity(item, "diameter"),
                        roughness_m=quantity(item, "roughness"))
        elif item.tag == "resistor":
            edge["resistance"] = {"model": "drag", "zeta": float(item.find("dragFactor").attrib["value"]),
                                  "diameter_m": quantity(item, "diameter")}
        elif item.tag == "shortPipe":
            edge["kind"] = "short_pipe"
        elif item.tag == "compressorStation":
            edge["declares_internal_bypass"] = item.get("internalBypassRequired") == "1"
            edge["pressure_ratio"] = 1.0 if edge["declares_internal_bypass"] else 1.03
            active.append(edge)
            continue
        elif item.tag == "controlValve":
            edge["outlet_pressure_pa_abs"] = 3.5e6
            active.append(edge)
            continue
        elif item.tag != "valve":
            raise ValueError(f"unsupported GasLib connection {edge}")
        passive.append(edge)
    return nodes, passive, active, heights.pop()


def comparisons(nodes, edges):
    return [
        {"path": f"/{group}/{name}/{field}", "relative_tolerance": 0.001, "absolute_tolerance": absolute}
        for group, names, field, absolute in (
            ("nodes", nodes, "pressure_pa_abs", 0),
            ("edges", (edge["id"] for edge in edges), "mass_flow_kg_s", 1e-9),
        )
        for name in sorted(names)
    ]


def anchor_balanced_components(nodes, edges, pressure, injection, full):
    neighbors = {name: set() for name in nodes}
    for edge in edges:
        start, end = edge["from"], edge["to"]
        neighbors[start].add(end)
        neighbors[end].add(start)
    unvisited = set(nodes)
    anchors = []
    while unvisited:
        root = min(unvisited)
        component = {root}
        pending = [root]
        for node in pending:
            new = neighbors[node] - component
            component.update(new)
            pending.extend(sorted(new))
        unvisited.difference_update(component)
        if component.isdisjoint(pressure):
            balance = math.fsum(injection.get(name, 0) for name in sorted(component))
            if abs(balance) > 1e-9:
                raise ValueError(f"unbalanced passive component at {root}: {balance} kg/s")
            pressure[root] = full["nodes"][root]["pressure_pa_abs"]
            anchors.append({"node": root, "component": sorted(component),
                            "balance_kg_s": balance, "pressure_pa_abs": pressure[root]})
    return anchors


def verify_reduction(full, passive, fields):
    for field in fields:
        group, name, key = field["path"][1:].split("/")
        original, reduced = full[group][name][key], passive[group][name][key]
        if not math.isclose(original, reduced, rel_tol=1e-9, abs_tol=1e-8):
            raise ValueError(f"cut does not reproduce {group}/{name}/{key}: {original} vs {reduced}")


def net_injections(names, edges, solution):
    injection = dict.fromkeys(names, 0.0)
    outlet = solution["edges"]
    for edge in edges:
        flow = outlet[edge["id"]]["mass_flow_kg_s"]
        injection[edge["from"]] += flow
        injection[edge["to"]] -= flow
    return injection


def reduce_case(args, size, checksums):
    base = f"GasLib-{size}"
    net_name, scn_name = f"{base}.net", f"{base}.scn"
    nodes, edges, active, datum = parse_network(load_xml(args.dat, net_name, checksums))
    (scenario,) = load_xml(args.dat, scn_name, checksums).findall("scenario")
    nomination = read_nomination(scenario, nodes)
    sources = sorted(name for name, node in nodes.items() if node["kind"] == "entry")
    if args.diagnostic_source_pressure_pa is not None:
        pressure = {sources[0]: args.diagnostic_source_pressure_pa}
    elif size in SINGLE_PRESSURE_PA:
        pressure = {sources[0]: SINGLE_PRESSURE_PA[size]}
    else:
        pressure = {name: nodes[name]["pressure_bounds_pa_abs"]["max"] for name in sources}
    if args.diagnostic_compressor_ratio is not None:
        for edge in active:
            if edge["kind"] == "compressorStation":
                edge["pressure_ratio"] = args.diagnostic_compressor_ratio
    injection = {name: value for name, value in nomination.items() if name not in pressure}
    network = {"nodes": [nodes[name] for name in sorted(nodes)], "edges": sorted(edges, key=lambda x: x["id"])}
    inputs = {"network": network, "gas": GAS, "closure": CLOSURE,
              "boundary_conditions": {"pressure_pa_abs": pressure, "mass_injection_kg_s": injection}}
    full = solve(inputs, active)
    p_violations = [
        (name, value)
        for name, row in full["nodes"].items()
        if not (nodes[name]["pressure_bounds_pa_abs"]["min"] - 1e-5
                <= (value := row["pressure_pa_abs"])
                <= nodes[name]["pressure_bounds_pa_abs"]["max"] + 1e-5)
    ]
    if p_violations:
        raise ValueError(f"reference outside declared absolute pressure bounds: {p_violations}")
    original_pressure = pressure.copy()
    original_injection = injection.copy()
    for edge in active:
        start, end = edge["from"], edge["to"]
        edge["oracle_flow_kg_s"] = flow = full["edges"][edge["id"]]["mass_flow_kg_s"]
        edge["oracle_upstream_pressure_pa_abs"] = full["nodes"][start]["pressure_pa_abs"]
        edge["oracle_downstream_pressure_pa_abs"] = downstream = full["nodes"][end]["pressure_pa_abs"]
        if end in pressure and abs(pressure[end] - downstream) > 1e-5:
            raise ValueError(f"inconsistent pressure replacements at {end}")
        pressure[end] = downstream
        injection[start] = injection.get(start, 0) - flow
    anchors = anchor_balanced_components(nodes, edges, pressure, injection, full)
    combined_injection = injection.copy()
    for name in pressure:
        injection.pop(name, None)
    case_id = f"v4_pandapipes_gaslib{size}"
    case = {"schema": "validation-case/v1", "id": case_id, "level": "V4", "kind": "steady",
            "input": inputs, "comparisons": comparisons(nodes, edges)}
    # The second solve uses the reduced input alone and never consumes the first solution as an initial guess.
    passive_result = run(case)
    verify_reduction(full, passive_result, case["comparisons"])
    full_injection = net_injections(nodes, edges + active, full)
    reduced_injection = net_injections(nodes, edges, passive_result)
    report = {"source_sha256": {name: checksums[name] for name in (net_name, scn_name)},
              "scenario_id": scenario.attrib["id"], "original_elevation_m": datum,
              "reference_pressure_pa_abs": original_pressure, "reference_mass_injection_kg_s": original_injection,
              "nominated_injection_at_reference_pressure_nodes_kg_s": {name: nomination[name] for name in original_pressure},
              "oracle_injection_at_reference_pressure_nodes_kg_s": {name: full_injection[name] for name in original_pressure},
              "oracle_injection_at_passive_pressure_nodes_kg_s": {name: reduced_injection[name] for name in sorted(pressure)},
              "cut_devices": active,
              "isolated_component_anchors": anchors,
              "flow_constraints_removed_at_pressure_nodes_kg_s": {
                  name: combined_injection[name] for name in sorted(pressure) if name in combined_injection
              },
              "full_model_pressure_pa_abs": {name: row["pressure_pa_abs"] for name, row in full["nodes"].items()}}
    folder = args.cases / case_id
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / "case.json"
    write_json(path, case)
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    command = f"back/oracles/run.sh pandapipes {case_id} --generated-on {args.generated_on}"
    write_json(folder / "oracle.json", output(case, digest, "pandapipes", pp.__version__, args.generated_on,
                                             command, passive_result))
    write_json(folder / "reduction.json", report)
    print(f"{case_id}: {len(nodes)} node pressures, {len(edges)} passive flows, {len(active)} cuts")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dat", type=Path, required=True)
    parser.add_argument("--checksums", type=Path, required=True)
    parser.add_argument("--cases", type=Path, required=True)
    parser.add_argument("--generated-on", type=datetime.date.fromisoformat, required=True)
    parser.add_argument("--diagnostic-source-pressure-pa", type=float)
    parser.add_argument("--diagnostic-compressor-ratio", type=float)
    parser.add_argument("size", nargs="+", type=int, choices=TEST_NETWORK_SIZES)
    args = parser.parse_args()
    for name in ("diagnostic_source_pressure_pa", "diagnostic_compressor_ratio"):
        value = getattr(args, name)
        if value is not None and not (math.isfinite(value) and value > 0):
            parser.error(f"{name} must be finite and positive")
    checksums = {name: digest for digest, name in (line.split() for line in args.checksums.read_text().splitlines())}
    for size in args.size:
        reduce_case(args, size, checksums)


if __name__ == "__main__":
    main()
