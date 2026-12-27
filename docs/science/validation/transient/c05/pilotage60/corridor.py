"""Choisir une seule zone de raffinement sur la paire d'apprentissage à 75 s."""
from collections import defaultdict
import heapq
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "fenetre59"))
from relecture59 import bank, hourly, require

HISTORY = json.loads((HERE.parent / "fenetre59/resultats.json").read_bytes())
TRAJECTORIES = {
    "milieu75": "0adbcc132c893039f3ab437790af6ad5b70c7a02070e902cbaac1ffd9d875cc7",
    "milieu37.5": "ef8e98ac4497163e6f540ce0ebde50173ab30f32119f39b38ffadedd1b7cbc24",
    "fines75": "8169f750c2f89a991cd6bd1488cc459542dc4aa66f8572f98971378cba254e16",
    "fines37.5": "b3defb58c5f05f37f320dc8c76f8b6a91bd08a66a647888ad7da5b57c703fb01",
}


def trajectory(day):
    return bank.fingerprint({k: v for k, v in day.items() if k not in ("elapsed_s", "peak_rss_kib")})


def corridor(graph, starts, depth):
    """Inclure les conduites qui alimentent un nœud atteint avant depth secondes."""
    distance = dict.fromkeys(starts, 0.)
    queue = [(0., node) for node in sorted(starts)]
    selected = set()
    while queue:
        elapsed, node = heapq.heappop(queue)
        if elapsed != distance[node]:
            continue
        for upstream, pipe, duration in graph.get(node, []):
            if pipe:
                selected.add(pipe)
            arrival = elapsed + duration
            if arrival < depth and arrival < distance.get(upstream, math.inf):
                distance[upstream] = arrival
                heapq.heappush(queue, (arrival, upstream))
    return sorted(selected)


def choose(archive, directory, hours=6):
    pair = []
    for key in ("milieu75", "fines75"):
        path = directory / (key + ".json")
        doc = json.loads(path.read_bytes())
        require(trajectory(doc["day"]) == TRAJECTORIES[key], key)
        pair.append(hourly(doc["day"], 24))
    a, b = pair
    require(all(a[t].keys() == b[t].keys() for t in a), "nœuds différents")
    starts = sorted(n for n in a[3600] if max(abs(a[t][n] - b[t][n]) for t in a) > 5)
    result = doc["result"]
    graph = defaultdict(list)
    require(bank.digest(archive / "GasLib-4197.net") == bank.MANIFEST["network_files"]["GasLib-4197.net"],
            "réseau modifié")
    for key, link in bank.prior.load(archive)[1].items():
        flow = result["flow"][key]
        if not flow:
            continue
        upstream, downstream = link.get("from"), link.get("to")
        if flow < 0:
            upstream, downstream = downstream, upstream
        pipe = None
        duration = 0.
        if key in result["pipe_density"]:
            pipe = key
            length = bank.value(link, "length", "km") * 1000
            diameter = bank.value(link, "diameter", "mm") / 1000
            densities = result["pipe_density"][key]
            volume = math.pi * (diameter / 2) ** 2 * length
            duration = volume * math.fsum(densities) / len(densities) / abs(flow)
            require(math.isfinite(duration) and duration > 0, "temps de parcours")
        graph[downstream].append((upstream, pipe, duration))
    selected = corridor(graph, starts, hours * 3600)
    require(selected, "aucune conduite sélectionnée")
    return dict(pipes=selected, subdivisions=10), starts


if __name__ == "__main__":
    settings, seeds = choose(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[4]))
    print(len(settings["pipes"]), seeds)
    Path(sys.argv[3]).write_text(json.dumps(settings, indent=2) + "\n")
