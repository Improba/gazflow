"""Reconstitue les indicateurs à partir des deux témoins publiés en lot 58."""
import hashlib
import json
import math
from pathlib import Path
import sys
import tarfile

HERE = Path(__file__).resolve().parent


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def hourly(day, count):
    data = {}
    for step in day["steps"]:
        if step.get("p"):
            t = step["t_s"]
            require(t not in data and len(step["p"]) == 4197, "sortie horaire")
            require(all(math.isfinite(p) and p > 0 for p in step["p"].values()), "pression")
            data[t] = step["p"]
    require(list(data) == [3600 * i for i in range(1, count + 1)], "horaires")
    return data


def differences(a, b):
    require(a.keys() == b.keys(), "temps différents")
    result = []
    for t, p in a.items():
        require(p.keys() == b[t].keys(), "nœuds différents")
        gap, node = max((abs(p[n] - b[t][n]), n) for n in p)
        result.append(dict(t_s=t, gap_pa=gap, node=node))
    return result


def propagate(previous, residuals, lookback, threshold):
    """Conserver les marques et reporter l'indicateur sur les intervalles en amont."""
    require(len(previous) == len(residuals) and previous, "taille des séries")
    require(type(lookback) is int and lookback >= 0 and math.isfinite(threshold)
            and threshold > 0, "réglage de la mémoire")
    marked = []
    for (time, gap), row in zip(previous, residuals):
        require(math.isfinite(time) and time > (marked[-1][0] if marked else 0)
                and time == row["t_s"], "dates incompatibles")
        value = row["gap_pa"]
        require(all(math.isfinite(x) and x >= 0 for x in (value, gap)), "indicateur")
        marked.append([time, gap])
        if value > threshold:
            for entry in marked[-(lookback + 1):]:
                entry[1] = max(entry[1], value)
    return marked


def generate(archive, directory):
    days = json.loads((HERE.parent / "convergence58/campagne.json").read_bytes())["cases"]["1590"]["days"]
    rows = []
    with tarfile.open(archive) as source:
        for h in (150, 75):
            name = f"j1590-{h}-thermal_relaxation.json"
            raw = source.extractfile("stock/temoins/" + name).read()
            require(hashlib.sha256(raw).hexdigest() == days[name]["sha256"], name)
            rows.append(hourly(json.loads(raw)["day"], 24))
    gaps = [[v["t_s"], v["gap_pa"]] for v in differences(*rows)]
    (directory / "ind_jour.json").write_text(json.dumps(gaps) + "\n")
    return gaps


if __name__ == "__main__":
    root = Path(sys.argv[2])
    initial = generate(Path(sys.argv[1]), root)
    if len(sys.argv) == 4:
        require(sys.argv[3] == "--memoire", "option inconnue")
        pair = [hourly(json.loads((root / f"local{h}.json").read_bytes())["day"], 24)
                for h in (75, 37.5)]
        extended = propagate(initial, differences(*pair), 6, 5.)
        (root / "ind_memoire.json").write_text(json.dumps(extended) + "\n")
