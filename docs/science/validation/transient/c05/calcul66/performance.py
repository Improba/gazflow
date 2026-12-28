"""Comparer quatre passages du même témoin à l'archive, sans tolérance sur les sorties."""
from collections import Counter
import json
from pathlib import Path
import sys

from sondes import HERE, comparison, require
from controle import Bench
from corridor import bank, choose, trajectory

CONTROL = json.loads((HERE.parent/"pilotage60/combine.json").read_bytes())["runs"]


def costs(lines, day, profile):
    calls, ns, dates = Counter(), Counter(), []
    for line in lines:
        if not line.startswith("COUT "):
            continue
        if profile:
            _, time, payload = line.split(" ", 2)
            dates.append(float(time))
        else:
            _, payload = line.split(" ", 1)
            dates.append(86400.)
        for k, (count, duration) in json.loads(payload).items():
            require(type(count) is int and count > 0 and type(duration) is int and duration >= 0,
                    "mesure invalide")
            calls[k] += count
            ns[k] += duration
    require(dates == ([s["t_s"] for s in day["steps"] if s["detailed"]] if profile else [86400.]),
            "chronométrage incomplet")
    return {k: dict(calls=calls[k], seconds=v/1e9) for k, v in ns.most_common()}


def audit(archive, directory, paired=False):
    bench = Bench(archive, directory)
    history = directory/"historique"
    selection, _ = choose(archive, history, 24)
    baseline = {}
    for grid in (75, 37.5):
        path = history/f"combine{grid}.json"
        require(bank.digest(path) == CONTROL[str(grid)]["sha256"], "archive différente")
        doc = json.loads(path.read_bytes())
        baseline[grid] = doc["day"]
    initial = doc["result"]["p"]["innode_1758"]
    previous = comparison(baseline[75], baseline[37.5], initial)
    expected = trajectory(baseline[75])
    runs = {}
    names = ("A1", "B1", "B2", "A2") if paired else ("profil", "reference", "serie", "parallele")
    for name in names:
        path = directory/(name+".json")
        doc = json.loads(path.read_bytes())
        day = doc["day"]
        row, _ = bench.audit(doc, 75, baseline[75]["actions"], refinement=selection)
        require(trajectory(day) == expected, "trajectoire différente " + name)
        require(row["gates"]["limits_and_mass"] and row["balance_kg"] <= 1e-7, name)
        logs = (directory/(name+".log")).read_text().splitlines()
        total = costs(logs, day, name == "profil")
        requested = {"serie": "transport_serial", "parallele": "transport_two_blocks",
                     "B1": "transport_serial", "B2": "transport_serial"}.get(name)
        require({k for k in total if k in ("transport_serial", "transport_two_blocks")}
                == ({requested} if requested else set()), "mode de transport inattendu")
        runs[name] = dict(sha256=bank.digest(path), elapsed_s=day["elapsed_s"],
                          peak_rss_kib=day["peak_rss_kib"], costs=total)
    if paired:
        require(runs["B1"]["costs"]["transport_serial"]["calls"]
                == runs["B2"]["costs"]["transport_serial"]["calls"], "couverture différente")
    else:
        require(runs["serie"]["costs"]["transport_serial"]["calls"]
                == runs["parallele"]["costs"]["transport_two_blocks"]["calls"], "couverture différente")
    return dict(trajectory=expected, observed_steps=row["observed_steps"], balance_kg=row["balance_kg"],
                stock_change_kg=row["stock_change_kg"], previous=previous, runs=runs)


if __name__ == "__main__":
    print(json.dumps(audit(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:] == ["--abba"]),
                     indent=2, allow_nan=False))
