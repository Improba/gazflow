"""Audit the optional zero-gauge study interpretation of the original GasLib-39."""
import argparse
from collections import Counter
from decimal import Decimal
from hashlib import sha256
import json
from pathlib import Path
import xml.etree.ElementTree as ET

STEM = "GasLib-39-v1-20231119"
NET_SHA = "f13a0fcb0454d7a8fdaa94918a2337cc006dba315ed2d23b8423eabf53251e9d"
CS_SHA = "73655bfdbf996867cb9d0445a22021eb6e3f4f9a5f411cb4dcdc49414dc6f6ec"
SCENARIOS_SHA = "e9fe710c42a9ee5cac0f8e967aa81876b8bf4558c55414b870602003a5103e62"
ATMOSPHERE_PA = 101325
BARS_TO_PA = 100000
FLOW_UNIT = "1000m_cube_per_hour"
REVIEW_SCHEMA = "gazflow-gaslib-inlet-pressure-review/v1"
SCHEMA_DOC = "https://gaslib.zib.de/download/schemaDocumentation.pdf"
KINDS = Counter(pipe=28, valve=7, controlValve=4, compressorStation=2)
DEVICES = {"CS_NW", "CS_SE", "CV_E", "CV_W", "CV_NE_1", "CV_NE_2"}
PRESSURE_FIELDS = ("pressure", "contractPressure")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def local_name(element):
    return element.tag.rsplit("}", 1)[-1]


def id_table(section):
    table = {element.attrib["id"]: element for element in section}
    require(len(table) == len(section), "duplicate ID")
    return table


def pressure_pa(element):
    units = {"bar": 0, "barg": ATMOSPHERE_PA}
    pressure = Decimal(element.attrib["value"]) * BARS_TO_PA + units[element.get("unit", "barg")]
    require(pressure == pressure.to_integral_value(), "expected an integral pressure in Pa")
    return int(pressure)


def lower_pressure_effect(node_minimum, device_minimum):
    if device_minimum is None:
        return node_minimum
    return max(node_minimum, device_minimum)


def audit_device(device, nodes):
    key, upstream = device.attrib["id"], device.attrib["from"]
    declared, = device.findall("{*}pressureInMin")
    require(declared.get("unit") == "bar" and pressure_pa(declared) == 0,
            f"{key}: expected explicit zero absolute unit")
    node = nodes[upstream]
    topology_min = pressure_pa(node.find("{*}pressureMin"))
    topology_max = pressure_pa(node.find("{*}pressureMax"))
    require(topology_min <= topology_max, f"{key}: empty upstream interval")
    return {
        "upstream_node": upstream, "downstream_node": device.attrib["to"],
        "physical_node_min_pa_abs": topology_min,
        "effective_min_without_device_bound_pa_abs": lower_pressure_effect(topology_min, None),
        "effective_min_with_literal_zero_pa_abs": lower_pressure_effect(topology_min, pressure_pa(declared)),
        "effective_min_with_zero_gauge_pa_abs": lower_pressure_effect(topology_min, ATMOSPHERE_PA),
        "zero_gauge_slack_at_minimum_pa": topology_min - ATMOSPHERE_PA,
        "largest_redundant_device_min_pa_abs": topology_min,
    }


def read_nomination(raw, name, boundaries):
    scenario, = ET.fromstring(raw).findall("{*}scenario")
    require(scenario.attrib["id"] == name, f"unexpected scenario ID {name}")
    nodes = id_table(scenario.findall("{*}node"))
    require(nodes.keys() == boundaries.keys(), f"{name}: coverage of nominated ports")
    ports, pressure_count = {}, 0
    for identifier, node in nodes.items():
        direction = node.attrib["type"]
        require(direction == boundaries[identifier], f"{name}/{identifier}: port direction")
        flow, = node.findall("{*}flow")
        require(flow.attrib["bound"] == "both" and flow.get("unit", FLOW_UNIT) == FLOW_UNIT,
                f"{name}/{identifier}: expected fixed norm volume")
        ports[identifier] = Decimal(flow.attrib["value"]) * (1 if direction == "entry" else -1)
        pressure_count += sum(local_name(entry) in PRESSURE_FIELDS for entry in node)
    # This pinned case contains only fixed flows; do not silently ignore new pressure data.
    require(pressure_count == 0, f"{name}: unexpected nomination pressure data")
    return {
        "fixed_ports": len(ports), "nomination_pressure_constraints": pressure_count,
        "flow_unit": FLOW_UNIT, "flow_values_without_explicit_unit": sum(
            node.find("{*}flow").get("unit") is None for node in nodes.values()
        ),
        "total_injection_normal_m3_h": str(1000 * sum(ports[n] for n in nodes if boundaries[n] == "entry")),
        "unbalanced_normal_m3_h": str(1000 * sum(ports.values())),
    }


def audit(folder):
    net = (folder / f"{STEM}.net").read_bytes()
    catalogue = (folder / f"{STEM}.cs").read_bytes()
    require(sha256(net).hexdigest() == NET_SHA, "unexpected topology fingerprint")
    require(sha256(catalogue).hexdigest() == CS_SHA, "unexpected compressor catalogue fingerprint")
    document = ET.fromstring(net)
    nodes = id_table(document.find("{*}nodes"))
    edges = id_table(document.find("{*}connections"))
    require(len(nodes) == 39 and Counter(map(local_name, edges.values())) == KINDS,
            "unexpected topology counts")
    require(all({e.attrib["from"], e.attrib["to"]} <= nodes.keys() for e in edges.values()),
            "missing edge endpoint")

    boundary_type = {"source": "entry", "sink": "exit"}
    boundaries = {k: boundary_type[local_name(n)] for k, n in nodes.items()
                  if local_name(n) in boundary_type}
    require(Counter(boundaries.values()) == {"entry": 2, "exit": 5}, "unexpected boundary counts")
    targets = {k for k, e in edges.items() if e.find("{*}pressureInMin") is not None
               and pressure_pa(e.find("{*}pressureInMin")) == 0}
    require(targets == DEVICES, "unexpected set of zero pressure minima")

    manifest = sha256()
    cases = {}
    files = sorted(folder.glob(f"{STEM}_*.scn"))
    require(len(files) == 10, "expected ten nominations")
    for index, path in enumerate(files, 1):
        require(path.name == f"{STEM}_{index:02}.scn", f"unexpected case {path.name}")
        raw = path.read_bytes()
        manifest.update(f"{sha256(raw).hexdigest()}  {path.name}\n".encode("ascii"))
        cases[f"{index:02}"] = read_nomination(raw, f"GasLib_39_scenario_{index:02}", boundaries)
    require(manifest.hexdigest() == SCENARIOS_SHA, "unexpected nomination manifest fingerprint")
    # All nominations preserve the topology pressure minima; there are no scenario pressure limits.
    devices = {k: audit_device(edges[k], nodes) for k in sorted(targets)}
    unchanged = all(d["effective_min_without_device_bound_pa_abs"] ==
                    d["effective_min_with_literal_zero_pa_abs"] ==
                    d["effective_min_with_zero_gauge_pa_abs"] for d in devices.values())
    require(unchanged, "the zero-gauge review changes at least one effective pressure floor")
    return {
        "topology_sha256": NET_SHA, "catalogue_sha256": CS_SHA,
        "nomination_manifest_sha256": SCENARIOS_SHA,
        "node_count": len(nodes), "edge_count": len(edges),
        "pressure_basis": "absolute_pa", "atmosphere_pa_abs": ATMOSPHERE_PA,
        "device_bounds": devices, "nominations": cases,
        "nomination_device_pairs_with_unchanged_floor": len(devices)*len(cases),
    }


def zero_gauge_review(report):
    return {
        "schema_version": REVIEW_SCHEMA,
        "net_sha256": report["topology_sha256"],
        "atmosphere_pa_abs": report["atmosphere_pa_abs"],
        "decisions": [
            {
                "object": key,
                "source": (
                    f"Hypothèse d’étude GasLib-39, correction du zéro vers le minimum documenté. "
                    f"{SCHEMA_DOC}#page={105 if key.startswith('CS_') else 93}. "
                    "Pression minimale nodale amont indépendante de 25 bar absolus."
                ),
                "interpretation": {"kind": "zero_gauge"},
            }
            for key in report["device_bounds"]
        ],
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("--emit-review", action="store_true", help="emit the optional GazFlow study review")
    args = parser.parse_args()
    report = audit(args.corpus)
    print(json.dumps(zero_gauge_review(report) if args.emit_review else report, indent=2, ensure_ascii=False))
