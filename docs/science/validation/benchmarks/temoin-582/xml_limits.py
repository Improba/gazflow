"""Contrôle des 609 débits de branche et des plages de pression aux ports."""
import hashlib
import math
import xml.etree.ElementTree as ET


def kind(node):
    return node.tag.split("}")[-1]


def limits(node, density):
    result = {}
    for c in node:
        key = kind(c)
        if key in ("flowMin", "flowMax"):
            if c.attrib["unit"] != "1000m_cube_per_hour":
                raise ValueError(f"unité de débit {key}")
            result[key] = float(c.attrib["value"]) * density / 3.6
        elif key in ("pressureMax", "pressureMin", "pressureInMin", "pressureOutMax",
                     "pressureDifferentialMax", "pressureDifferentialMin"):
            if c.attrib["unit"] != "bar":
                raise ValueError(f"unité de pression {key}")
            result[key] = 100000 * float(c.attrib["value"])
    return result


def read_network(path, inputs, density):
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != inputs["GasLib-582.net"]:
        raise ValueError("empreinte du fichier .net")
    root = ET.fromstring(raw)
    nodes = {e.attrib["id"]: (kind(e), limits(e, density)) for e in root[-2]}
    links = {e.attrib["id"]: (e.attrib["from"], e.attrib["to"], limits(e, density))
             for e in root[-1]}
    if len(links) != 609 or len(nodes) != 582:
        raise ValueError("inventaire XML")
    return nodes, links


def gap_flow(q, bounds):
    return max(0, bounds["flowMin"] - q, q - bounds["flowMax"])


def gap_pressure(a, b, bounds):
    # Le différentiel physique maximal est testé en valeur absolue.
    return max(0, bounds.get("pressureInMin", 0) - a, b - bounds.get("pressureOutMax", math.inf),
               max(a, b) - bounds.get("pressureMax", math.inf),
               abs(a - b) - bounds.get("pressureDifferentialMax", math.inf),
               bounds.get("pressureDifferentialMin", 0) - abs(a - b))


def check_ports(run, xml, tol):
    nodes, links = xml
    index = {name: j for j, (name, _, _) in enumerate(run["nodes"])}
    entries = []
    for name, lo, hi in run["nodes"]:
        label, bounds = nodes[name]
        if (lo, hi) != (bounds["pressureMin"], bounds["pressureMax"]):
            raise ValueError(f"pression XML de {name}")
        if label in ("source", "sink"):
            entries.append((name, index[name], -1 if label == "sink" else 1, bounds))
    branches = []
    for name, a, b in run["links"]:
        start, end, bounds = links[name]
        if (a, b) != (start, end):
            raise ValueError(f"orientation XML de {name}")
        branches.append((name, index[a], index[b], bounds))
    q_bad, p_bad, node_bad = {}, {}, {}
    observed = "injections_kg_s" in run["samples"][0]
    for row in run["samples"]:
        p = row["pressure_pa"]
        for (name, a, b, bounds), q in zip(branches, row["flow_kg_s"], strict=True):
            gap = gap_flow(q, bounds)
            if gap > tol["sink_flow_kg_s"]:
                q_bad[name] = max(gap, q_bad.get(name, 0))
            gap = gap_pressure(p[a], p[b], bounds)
            if gap > tol["station_ratio_residual_pa"]:
                p_bad[name] = max(gap, p_bad.get(name, 0))
        if observed:
            injection = row["injections_kg_s"]
            if len(injection) != len(nodes) or not all(math.isfinite(x) for x in injection):
                raise ValueError("injections incomplètes")
            for name, i, sign, bounds in entries:
                gap = gap_flow(sign * injection[i], bounds)
                if gap > tol["sink_flow_kg_s"]:
                    node_bad[name] = max(gap, node_bad.get(name, 0))
            if run["mode"] == "directed":
                q = abs(injection[index["innode_26"]])
                if q > tol["sink_flow_kg_s"]:
                    node_bad["innode_26"] = max(q, node_bad.get("innode_26", 0))
    return dict(branches=len(branches), terminals=len(entries) if observed else 0,
                max_branch_flow_gaps_kg_s=q_bad, max_branch_pressure_gaps_pa=p_bad,
                max_terminal_flow_gaps_kg_s=node_bad if observed else None,
                branch_limits_ok=not (q_bad or p_bad), terminal_limits_ok=not node_bad if observed else None)
