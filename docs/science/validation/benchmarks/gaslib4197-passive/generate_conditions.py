"""Construct the 4197 benchmark boundaries from the pinned GasLib topology."""

import argparse
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
import xml.etree.ElementTree as ET

import networkx as nx

EXPECTED_SHA256 = {
    "GasLib-4197.cs": "f52af22b29a790480f7ca8e291dd5de7f0f4bbed0094cf6e2e2c88d2b43ca338",
    "GasLib-4197.net": "fc7b6837dd0ea2189df97f1c6b580299811ebae5f46f529a578ae016b6c694b1",
}
ACTIVE = {"compressorStation", "controlValve"}
TERMINAL = {"source", "sink"}
LUMPED_TRANSFER_KG_S = 0.12
LOCAL_TRANSFER_KG_S = 0.02
# Conservative bound for methane at 101325 Pa / 273.15 K. The hydraulic
# verifier converts the published bounds with the actual GERG normal density.
DENSITY_LOWER_BOUND_KG_M3 = 0.70
CAPACITY_BUFFER_KG_S = 1.8
APPROXIMATE_CHI_M2_S2 = 145000


def value(node, name):
    field = node.find(name)
    if field is None:
        return None
    unit = field.get("unit", "")
    if unit == "barg":
        return float(field.attrib["value"]) + 1.01325
    if unit not in ("", "m", "bar", "1000m_cube_per_hour"):
        raise ValueError(f"unexpected GasLib unit {unit} for {name}")
    return float(field.attrib["value"])


def endpoints(edge):
    return edge.attrib["from"], edge.attrib["to"]


def index(elements):
    return {element.attrib["id"]: element for element in elements}


def load(data_dir):
    for name, checksum in EXPECTED_SHA256.items():
        if hashlib.sha256((data_dir / name).read_bytes()).hexdigest() != checksum:
            raise ValueError(f"unexpected revision for {name}")
    root = ET.parse(data_dir / "GasLib-4197.net").getroot()
    for element in root.iter():
        element.tag = element.tag.rsplit("}", 1)[-1]
    return index(root.find("nodes")), index(root.find("connections"))


class Groups:
    """Union-find with additive offsets and admissible intervals on root pressure."""

    def __init__(self, ranges, ports):
        self.parent = {name: name for name in ranges}
        self.offset = dict.fromkeys(ranges, 0.)
        self.ranges = ranges.copy()
        self.size = dict.fromkeys(ranges, 1)
        self.has_port = {name: name in ports for name in ranges}

    def locate(self, name):
        parent = self.parent[name]
        if parent == name:
            return name, 0.
        root, offset = self.locate(parent)
        self.parent[name] = root
        self.offset[name] += offset
        return root, self.offset[name]

    def merge(self, start, end, drop):
        start_root, start_offset = self.locate(start)
        end_root, end_offset = self.locate(end)
        if start_root == end_root:
            return abs(start_offset - end_offset - drop) < 1e-8
        shift = start_offset - end_offset - drop
        if self.size[start_root] < self.size[end_root]:
            start_root, end_root, shift = end_root, start_root, -shift
        a_lo, a_hi = self.ranges[start_root]
        b_lo, b_hi = self.ranges[end_root]
        lo, hi = max(a_lo, b_lo - shift), min(a_hi, b_hi - shift)
        if hi - lo < 0.01:
            return False
        self.parent[end_root] = start_root
        self.offset[end_root] = shift
        self.ranges[start_root] = lo, hi
        self.size[start_root] += self.size[end_root]
        self.has_port[start_root] |= self.has_port[end_root]
        return True


def open_bridging_valves(nodes, passive, fixed, valves, ports, altitude_scale):
    limits = {
        name: [value(node, "pressureMin") * altitude_scale[name], value(node, "pressureMax") * altitude_scale[name]]
        for name, node in nodes.items()
    }
    for edge in passive.values():
        cap = value(edge, "pressureMax")
        if cap is not None:
            for name in endpoints(edge):
                limits[name][1] = min(limits[name][1], cap * altitude_scale[name])
    pressure = Groups(limits, ports)
    flat = Groups(limits, ports)
    for name, edge in sorted(passive.items()):
        if name in fixed or name in valves:
            continue
        start, end = endpoints(edge)
        if not (pressure.merge(start, end, 0.) and flat.merge(start, end, 0.)):
            raise ValueError(f"incompatible pressure interval through {name}")
    for name, edge in fixed.items():
        start, end = endpoints(edge)
        drop = value(edge, "pressureLoss") * altitude_scale[start]
        if not pressure.merge(start, end, drop):
            raise ValueError(f"incompatible fixed forward drop at {name}")
    closed = set(valves)
    while True:
        def priority(name):
            start, end = endpoints(valves[name])
            port_count = sum(flat.has_port[flat.locate(node)[0]] for node in (start, end))
            return port_count, name

        opened = set()
        for name in sorted(closed, key=priority):
            start, end = endpoints(valves[name])
            if pressure.locate(start)[0] == pressure.locate(end)[0]:
                continue
            if pressure.merge(start, end, 0.):
                if not flat.merge(start, end, 0.):
                    raise ValueError(f"incompatible pressure interval after opening {name}")
                opened.add(name)
        if not opened:
            return pressure, closed
        closed.difference_update(opened)


def available_directions(nodes, active):
    capacity = defaultdict(lambda: [0., 0.])
    for edge in active.values():
        start, end = endpoints(edge)
        lo = value(edge, "flowMin") * DENSITY_LOWER_BOUND_KG_M3 / 3.6
        hi = value(edge, "flowMax") * DENSITY_LOWER_BOUND_KG_M3 / 3.6
        capacity[start][0] -= hi
        capacity[start][1] -= lo
        capacity[end][0] += lo
        capacity[end][1] += hi
    supply = {name for name, node in nodes.items()
              if node.tag == "source" or (node.tag == "innode" and capacity[name][1] >= CAPACITY_BUFFER_KG_S)}
    withdrawal = {name for name, node in nodes.items()
                  if node.tag == "sink" or (node.tag == "innode" and capacity[name][0] <= -CAPACITY_BUFFER_KG_S)}
    return supply, withdrawal


def transfers(nodes, graph, components, fixed, supply, withdrawal):
    without_losses = graph.copy()
    for name, edge in fixed.items():
        without_losses.remove_edge(*endpoints(edge), key=name)
    group = {name: members for members in nx.connected_components(without_losses) for name in members}
    injection = defaultdict(float)
    for name, edge in fixed.items():
        start, end = endpoints(edge)
        possible_in = group[start] & supply
        possible_out = group[end] & withdrawal
        if not possible_in or not possible_out or group[start] == group[end]:
            raise ValueError(f"no separated supply and withdrawal for fixed loss {name}")
        source = min(possible_in, key=lambda n: (nodes[n].tag != "source", nx.shortest_path_length(without_losses, n, start), n))
        sink = min(possible_out, key=lambda n: (nodes[n].tag != "sink", nx.shortest_path_length(without_losses, end, n), n))
        injection[source] += LUMPED_TRANSFER_KG_S
        injection[sink] -= LUMPED_TRANSFER_KG_S
    for members in components:
        possible_in = members & supply
        if not possible_in:
            continue
        source = min(possible_in, key=lambda n: (nodes[n].tag != "source", n))
        possible_out = (members & withdrawal & group[source]) - {source}
        if possible_out:
            sink = min(possible_out, key=lambda n: (nodes[n].tag != "sink", nx.shortest_path_length(without_losses, source, n), n))
            injection[source] += LOCAL_TRANSFER_KG_S
            injection[sink] -= LOCAL_TRANSFER_KG_S
    if sum(max(q, 0.) for q in injection.values()) * 1.01 > CAPACITY_BUFFER_KG_S:
        raise ValueError("planned transfer exceeds the cut-port allowance, including the neighboring load")
    return injection


def generate(data_dir):
    nodes, edges = load(data_dir)
    active = {name: edge for name, edge in edges.items() if edge.tag in ACTIVE}
    passive = {name: edge for name, edge in edges.items() if name not in active}
    fixed = {name: edge for name, edge in passive.items() if edge.find("pressureLoss") is not None}
    valves = {name: edge for name, edge in passive.items() if edge.tag == "valve"}
    ports = {name for edge in active.values() for name in endpoints(edge)}
    ports.update(name for name, node in nodes.items() if node.tag in TERMINAL)
    altitude_scale = {name: math.exp(9.80665 * value(node, "height") / APPROXIMATE_CHI_M2_S2)
                      for name, node in nodes.items()}
    pressure_groups, closed = open_bridging_valves(nodes, passive, fixed, valves, ports, altitude_scale)
    graph = nx.MultiGraph()
    graph.add_nodes_from(nodes)
    for name, edge in passive.items():
        if name not in closed:
            graph.add_edge(*endpoints(edge), key=name)
    components = sorted(nx.connected_components(graph), key=min)
    if any(not members & ports for members in components):
        raise ValueError("the passive component lacks an eligible physical pressure anchor")
    supply, withdrawal = available_directions(nodes, active)
    injections = transfers(nodes, graph, components, fixed, supply, withdrawal)
    pressure = {}
    for members in components:
        anchor = min(members & ports, key=lambda n: (nodes[n].tag != "source", n not in supply, n))
        root, offset = pressure_groups.locate(anchor)
        lo, hi = pressure_groups.ranges[root]
        pressure[anchor] = (((lo + hi) / 2.) + offset) / altitude_scale[anchor] * 1e5
        injections.pop(anchor, None)
    return {
        "source_sha256": EXPECTED_SHA256,
        "conditions": {"pressure_pa_abs": dict(sorted(pressure.items())),
                       "mass_injection_kg_s": dict(sorted(injections.items())),
                       "closed_elements": sorted(closed)},
        "fixed_loss_directions": dict.fromkeys(fixed, 1),
        "connected_components": len(components),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gaslib_dir", type=Path)
    args = parser.parse_args()
    print(json.dumps(generate(args.gaslib_dir), indent=2, allow_nan=False))
