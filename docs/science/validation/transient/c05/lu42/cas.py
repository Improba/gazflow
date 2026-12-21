"""Instantané de transport à partir du point dérivé echelle40."""
import json
from math import fsum, pi
from pathlib import Path
import sys
import xml.etree.ElementTree as ET


def make(net, point):
    root = ET.parse(net)
    result = json.loads(point.read_bytes())["result"]
    rates = result["flow"]
    ports = {k: [q, q] for k, q in rates.items()}
    if any(v["fuel_kg_s"] != 0 for v in result["stations"].values()):
        raise ValueError("combustible non nul")
    nodes = [dict(id=n.get("id"), kind="interior", elevation_m=0.)
             for n in root.find("{*}nodes")]
    edges, mass = [], {}
    for edge in root.find("{*}connections"):
        name = edge.get("id")
        simple = {k: edge.get(k) for k in ("id", "from", "to")}
        if edge.tag.endswith("}pipe"):
            length = float(edge.find("{*}length").get("value")) * 1000
            diameter = float(edge.find("{*}diameter").get("value")) / 1000
            density = result["pipe_density"][name]
            mass[name] = pi * (diameter/2)**2 * length * fsum(density)/len(density)
            simple.update(kind="pipe", length_m=length, diameter_m=diameter, roughness_m=.0001)
        else:
            simple["kind"] = "short_pipe"
        edges.append(simple)
    if (len(nodes), len(edges), len(mass)) != (4197, 4466, 3537):
        raise ValueError("réseau inattendu")
    # Keep one parcel train on a fast pipe long enough for the complete observation.
    selected = max((k for k in mass if rates[k] > 0 and mass[k]/rates[k] > 600),
                   key=lambda k: rates[k])
    return dict(network=dict(nodes=nodes, edges=edges), mass=mass, selected=selected,
                flows=dict(element_ports_kg_s=ports, external_kg_s=result["injection"],
                           fuel_kg_s={}, relative_mass_balance_tolerance=1e-12,
                           absolute_mass_balance_tolerance_kg_s=1e-10))


if __name__ == "__main__":
    print(json.dumps(make(Path(sys.argv[1]), Path(sys.argv[2])),
                     allow_nan=False, sort_keys=True, separators=(",", ":")))
