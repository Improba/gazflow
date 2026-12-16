"""Construit le cas passif commun à partir des révisions TRR154 et GasLib épinglées."""

import argparse
from collections import defaultdict
import gzip
from hashlib import sha256
import json
import math
from pathlib import Path
import runpy
from xml.etree import ElementTree as ET

ROOT = Path(__file__).parent
VERIFY = runpy.run_path(str(ROOT / "verifier-sources.py"))
require = VERIFY["require"]
tag = VERIFY["tag"]


def read_checked(path, expected):
    content = path.read_bytes()
    require(sha256(content).hexdigest() == expected, f"Empreinte invalide : {path}")
    return content


def ideal_darcy(diameter, roughness):
    require(0 < roughness < diameter, "Rugosité positive et inférieure au diamètre attendue")
    return (2 * math.log10(3.7 * diameter / roughness)) ** -2


def physical_dimension(node, key):
    value = node.find(f"{{*}}{key}")
    scale = {"m": 1.0, "km": 1000.0, "mm": 0.001}[value.attrib["unit"]]
    return float(value.attrib["value"]) * scale


def check_source_orientation(net, state):
    states = {edge.attrib["id"]: list(edge) for edge in state.find("{*}edges")}
    nodes = {
        node.attrib["id"]: {
            tag(quantity): float(quantity.attrib["value"]) for quantity in node.find("{*}nodedata")
        }
        for node in state.find("{*}nodes")
    }
    signed_outflow = defaultdict(float)
    endpoint_error_pa = 0.0
    for edge in net.find("{*}connections"):
        edge_id = edge.attrib["id"]
        rows = states[edge_id]
        if tag(edge) == "pipe":
            positions = [position.find("{*}space") for position in rows]
            require(all(position is not None and position.attrib["unit"] == "m" for position in positions),
                    f"Unités des positions invalides : {edge_id}")
            metres = [float(position.attrib["value"]) for position in positions]
            require(metres[0] == 0 and math.isclose(metres[-1], physical_dimension(edge, "length"), abs_tol=1e-6)
                    and all(a < b for a, b in zip(metres, metres[1:])), f"Positions invalides : {edge_id}")
        for side, sample, sign in (("from", rows[0], 1), ("to", rows[-1], -1)):
            node = edge.attrib[side]
            q = sample.find("{*}massflow")
            require(q is not None and q.attrib["unit"] == "kg_per_s", f"Unité de débit invalide : {edge_id}")
            signed_outflow[node] += sign * float(q.attrib["value"])
            if tag(edge) == "pipe":
                p = sample.find("{*}pressure")
                require(p is not None and p.attrib["unit"] == "bar", f"Unité de pression invalide : {edge_id}")
                endpoint_error_pa = max(endpoint_error_pa, abs(float(p.attrib["value"]) - nodes[node]["pressure"]) * 1e5)
    mass_error = max(abs(node["massflow"] - signed_outflow[name]) for name, node in nodes.items())
    require(endpoint_error_pa <= 1e-3 and mass_error <= 1e-6,
            "La direction from/to ne reproduit pas les pressions aux ports ou le bilan au nœud à t=0")
    return endpoint_error_pa, mass_error


def projected_network(net, state):
    original_nodes = {node.attrib["id"]: node for node in net.find("{*}nodes")}
    aliases = {node: node for node in original_nodes}
    raw_pressure = {
        node.attrib["id"]: 1e5 * float(node.find("{*}nodedata/{*}pressure").attrib["value"])
        for node in state.find("{*}nodes")
    }
    devices = {
        edge.attrib["id"]: edge.find("{*}edgedata")
        for edge in state.find("{*}edges")
    }
    require(set(original_nodes) == set(raw_pressure), "Identifiants des nœuds initiaux incompatibles")
    require(all(physical_dimension(node, "height") == 0 for node in original_nodes.values()),
            "Le banc requiert les réseaux plats GasLib-11 et GasLib-40")
    merges = []
    pipes = []
    dropped = []
    seed_flow = {}
    coefficients = {}
    connected = set()
    for edge in net.find("{*}connections"):
        edge_id = edge.attrib["id"]
        upstream, downstream = edge.attrib["from"], edge.attrib["to"]
        require(edge_id in devices, f"État initial manquant pour {edge_id}")
        connected.add(edge_id)
        evidence = devices[edge_id]
        kind = tag(edge)
        if kind == "pipe":
            flow = evidence.find("{*}massflow")
            require(flow is not None and flow.attrib["unit"] == "kg_per_s", f"Orientation ou unité de {edge_id}")
            seed_flow[edge_id] = float(flow.attrib["value"])
            length, diameter, roughness = (physical_dimension(edge, key) for key in ("length", "diameter", "roughness"))
            coefficients[edge_id] = ideal_darcy(diameter, roughness)
            pipes.append({
                "kind": "pipe", "id": edge_id, "from": upstream, "to": downstream,
                "length_m": length, "diameter_m": diameter, "roughness_m": roughness,
            })
        elif kind == "compressorStation":
            delta = evidence.find("{*}pressureDifference")
            require(delta is not None and delta.attrib["unit"] == "bar", f"Hausse initiale absente : {edge_id}")
            rise = 1e5 * float(delta.attrib["value"])
            gap = abs(raw_pressure[upstream] - raw_pressure[downstream])
            require(abs(rise) < 0.01 and gap < 0.01, f"Station active à t=0 : {edge_id}")
            representative = aliases[upstream]
            old = aliases[downstream]
            aliases = {node: representative if target == old else target for node, target in aliases.items()}
            merges.append({"id": edge_id, "upstream": upstream, "downstream": downstream,
                           "source_initial_pressure_rise_pa": rise})
        elif kind == "valve":
            require(evidence.find("{*}open").attrib["value"] == "0"
                    and float(evidence.find("{*}massflow").attrib["value"]) == 0,
                    f"Vanne initialement ouverte : {edge_id}")
            dropped.append(edge_id)
        else:
            raise ValueError(f"Ouvrage hors domaine dans le réseau : {edge_id} ({kind})")
    require(connected == set(devices), "Identifiants des ouvrages initiaux incompatibles")
    require(pipes, "Le réseau doit conserver des conduites")
    for pipe in pipes:
        for terminal in ("from", "to"):
            pipe[terminal] = aliases[pipe[terminal]]
        require(pipe["from"] != pipe["to"], f"Conduite réduite en boucle réflexive : {pipe['id']}")
    return aliases, pipes, raw_pressure, seed_flow, coefficients, merges, dropped


def read_boundaries(boundary, aliases, node_ids):
    pressure = {}
    flow = {}
    for node in boundary.find("{*}nodes"):
        node_id = aliases[node.attrib["id"]]
        if tag(node[0][1]) == "pressure":
            require(node_id not in pressure, f"Pressions fusionnées de façon ambiguë : {node_id}")
            pressure[node_id] = 100000 * float(node[0][1].attrib["value"])
        else:
            values = [float(row[1].attrib["value"]) for row in node]
            if node_id in flow:
                flow[node_id] = [a + b for a, b in zip(flow[node_id], values, strict=True)]
            else:
                flow[node_id] = values
    require(not (pressure.keys() & flow.keys()), "Pression et soutirage imposés à la même jonction")
    require((pressure.keys() | flow.keys()) <= node_ids, "Frontière hors réseau passif")
    return pressure, flow


def published_pressure_limits(net):
    results = {}
    for node in net.find("{*}nodes"):
        limits = {}
        for label, field in (("min", "pressureMin"), ("max", "pressureMax")):
            item = node.find(f"{{*}}{field}")
            if item is not None:
                require(item.attrib["unit"] == "bar", "Unité de pression de borne inconnue")
                limits[label] = float(item.attrib["value"]) * 1e5
        if limits:
            results[node.attrib["id"]] = limits
    return results


def construct(network_size, original_dir, network_file):
    contract = json.loads((ROOT / "network-contract.json").read_bytes())
    manifest = json.loads((ROOT / "sources.json").read_bytes())
    records = {record["kind"]: record for record in manifest["files"]
               if record["network"] == network_size and record["kind"] in {"bc", "initial"}}
    xml = {}
    at_zero = {}
    for kind, record in records.items():
        raw = read_checked(original_dir / record["file"], record["sha256"])
        _, at_zero[kind] = VERIFY["inspect_xml"](raw, record)
        xml[kind] = ET.fromstring(gzip.decompress(raw))
    require(all(math.isclose(at_zero["initial"][key], value, rel_tol=1e-10, abs_tol=1e-9)
                for key, value in at_zero["bc"].items()), "Frontières initiales des sources discordantes")
    network_digest = contract["gaslib_network_sha256"][str(network_size)]
    net = ET.fromstring(read_checked(network_file, network_digest))
    pressure_error, balance_error = check_source_orientation(net, xml["initial"])
    print(f"Orientation source à t=0 : écart pression {pressure_error:.3g} Pa, bilan {balance_error:.3g} kg/s")
    aliases, pipes, raw_pressure, seed_flow, darcy, merges, dropped = projected_network(net, xml["initial"])
    names = {node for pipe in pipes for node in (pipe["from"], pipe["to"])}
    require(set(aliases.values()) == names, "Jonction isolée dans le réseau projeté")
    pressure, flow = read_boundaries(xml["bc"], aliases, names)
    nodes = [{"id": node, "kind": "entry" if node in pressure else "exit" if node in flow else "interior",
              "elevation_m": 0.0} for node in sorted(names)]
    return {
        "size": network_size,
        "variant": "trr154_raw_boundaries",
        "contract": contract,
        "network": {"nodes": nodes, "edges": pipes},
        "source_sha256": {"net": network_digest, **{k: row["sha256"] for k, row in records.items()}},
        "source_pressure_pa_abs": raw_pressure,
        "source_node_limits_pa_abs": published_pressure_limits(net),
        "aliases": aliases,
        "pressure_pa_abs": pressure,
        "flow_kg_s": flow,
        "seed_flow_kg_s": seed_flow,
        "darcy": darcy,
        "merged_compressors": merges,
        "dropped_closed_valves": dropped,
        "profile_step_s": 60,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--size", type=int, choices=[11, 40], required=True)
    parser.add_argument("--trr154", type=Path, required=True)
    parser.add_argument("--network", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    case = construct(args.size, args.trr154, args.network)
    args.output.write_text(json.dumps(case, sort_keys=True, allow_nan=False) + "\n")
    print(f"GasLib-{args.size} : {len(case['network']['nodes'])} jonctions, {len(case['network']['edges'])} conduites")


if __name__ == "__main__":
    main()
