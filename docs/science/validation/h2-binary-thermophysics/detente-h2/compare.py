"""Contrôle GERG, hydrogène pur, Zhang et al. (2023), tableau 4."""
import argparse
import hashlib
import json
import math
from pathlib import Path
from statistics import mean

TEMPS = (298.15, 323.15, 348.15, 373.15, 398.15, 423.15)
# T, p et mu à deux décimales du tableau. Aucune conversion de pression manométrique.
SOURCE = "940ca6c6e5f36391c74c39702443c3e9d59bc8f9993a2d16427c126ddae660fb"


def inputs(path):
    numbers = path.read_text().replace("−", "-").split()
    if len(numbers) != 3 * 84:
        raise ValueError("Il faut les 84 triplets du tableau 4")
    data = sorted(zip(*[iter(map(float, numbers))] * 3, strict=True))
    for i, (t, p, mu) in enumerate(data):
        if t != TEMPS[i // 14] or round(p) != i % 14 or not mu < 0:
            raise ValueError(f"Triplet incompatible à l’indice {i}")
    if hashlib.sha256(json.dumps(data).encode()).hexdigest() != SOURCE:
        raise ValueError("Transcription différente du relevé contrôlé")
    return data


def prepare(data):
    for i, (t, p, _) in enumerate(data):
        yield dict(id=str(i), x_h2=1., temperature_k=t, pressure_pa_abs=round(p * 1e6))


def summary(rows):
    errors = [pred - obs for t, p, obs, pred in rows]
    worst = max(range(len(rows)), key=lambda i: abs(errors[i]))
    return dict(count=len(rows), negative=sum(r[-1] < 0 for r in rows),
                mean_signed=mean(errors), mean_abs=mean(map(abs, errors)),
                max_abs=abs(errors[worst]), max_at_k_mpa=rows[worst][:2],
                beyond_u=sum(abs(e) > .015 * abs(r[2]) for r, e in zip(rows, errors)),
                beyond_2u_rounding=sum(abs(e) > .03 * abs(r[2]) + .005
                                      for r, e in zip(rows, errors)))


def reduce(data, path):
    rows = []
    for i, (point, line) in enumerate(zip(data, path.read_text().splitlines(), strict=True)):
        value = json.loads(line)
        mu = value["joule_thomson_k_mpa"]
        if value["id"] != str(i) or type(mu) not in (int, float) or not math.isfinite(mu):
            raise ValueError(f"Sortie invalide à l’indice {i}")
        rows.append((*point, mu))
    return dict(table_sha256=SOURCE, overall=summary(rows),
                isotherms={str(t): summary([r for r in rows if r[0] == t]) for t in TEMPS})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("table", type=Path)
    parser.add_argument("results", type=Path, nargs="?")
    args = parser.parse_args()
    data = inputs(args.table)
    if args.results:
        print(json.dumps(reduce(data, args.results), indent=2, allow_nan=False))
    else:
        for record in prepare(data):
            print(json.dumps(record))
