"""Extract signed flow intervals and a passive serial path from GasLib-11 v1."""
import argparse
import hashlib
import json
from pathlib import Path
from xml.etree import ElementTree


def name(element):
    return element.tag.rsplit("}", 1)[-1]


def declared(element, tag, unit):
    item = element.find(f"{{*}}{tag}")
    if item is None or item.attrib["unit"] != unit:
        raise ValueError(f"{element.attrib['id']}: missing {tag} in {unit}")
    return float(item.attrib["value"])


def extract(raw):
    root = ElementTree.fromstring(raw)
    nodes = root.find("{*}nodes")
    connections = root.find("{*}connections")
    boundaries = [node for node in nodes if name(node) in {"source", "sink"}]
    densities = {
        declared(node, "normDensity", "kg_per_m_cube")
        for node in boundaries if name(node) == "source"
    }
    if len(densities) != 1:
        raise ValueError("Mass conversion needs the same normal density at every entry")
    rho, = densities
    kg_per_s_per_thousand_nm3_per_h = (1000.0 / 3600.0) * rho
    items = {}
    kinds = {}
    for item in [*boundaries, *connections]:
        kind = name(item)
        kinds[kind] = kinds.get(kind, 0) + 1
        minimum, maximum = (
            declared(item, tag, "1000m_cube_per_hour") for tag in ("flowMin", "flowMax")
        )
        # The file describes a sink's withdrawal magnitude, unlike signed injections.
        if kind == "sink":
            minimum, maximum = -maximum, -minimum
        row = {
            "id": item.attrib["id"],
            "kind": kind,
            "signed_flow_1000_nm3_h": [minimum, maximum],
            "signed_mass_kg_s": [
                minimum * kg_per_s_per_thousand_nm3_per_h,
                maximum * kg_per_s_per_thousand_nm3_per_h,
            ],
        }
        if item in connections:
            row.update({"from": item.attrib["from"], "to": item.attrib["to"]})
        items[row["id"]] = row

    source = "entry02"
    sink = "exit01"
    path = [
        ("pipe03_entry02_N03", True),
        ("pipe06_N03_N04", True),
        ("pipe05_N02_N04", False),
        ("pipe04_N02_exit01", True),
    ]
    limits = {
        source: items[source]["signed_mass_kg_s"][1],
        sink: -items[sink]["signed_mass_kg_s"][0],
    }
    node = source
    for pipe, forward in path:
        row = items[pipe]
        start, end = ("from", "to") if forward else ("to", "from")
        if row["kind"] != "pipe" or row[start] != node:
            raise ValueError(f"Incorrect route at {pipe}")
        node = row[end]
        bounds = row["signed_mass_kg_s"]
        limits[pipe] = bounds[1] if forward else -bounds[0]
    if node != sink:
        raise ValueError("Passive route does not reach the declared exit")
    bottleneck = min(limits, key=limits.__getitem__)
    return {
        "source_sha256": hashlib.sha256(raw).hexdigest(),
        "normal_density_kg_m3": rho,
        "node_count": len(nodes),
        "kinds_with_flow_bounds": kinds,
        "bounds": list(items.values()),
        "isolated_route": {
            "entry": source,
            "exit": sink,
            "pipes_and_directions": [list(member) for member in path],
            "graph_upper_kg_s": limits[bottleneck],
            "binding_bound": bottleneck,
            "graph_upper_after_any_route_pipe_outage_kg_s": 0.0,
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("network", type=Path)
    parser.add_argument("--check", type=Path)
    arguments = parser.parse_args()
    extracted = extract(arguments.network.read_bytes())
    if arguments.check is None:
        print(json.dumps(extracted, indent=2))
    elif extracted != json.loads(arguments.check.read_text()):
        raise SystemExit("GasLib-11 source or extracted signed flow limits differ")
    else:
        print("Topologie et bornes de débit GasLib-11 vérifiées.")


if __name__ == "__main__":
    main()
