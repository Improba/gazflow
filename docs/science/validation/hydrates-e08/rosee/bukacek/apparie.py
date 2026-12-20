"""Comparer les deux méthodes sur les mêmes triplets nominaux, après examen des agrégats."""
import argparse
import json
from pathlib import Path
import sys

import bukacek as b

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from rosee import LiquidDew, content


def paired(rows, model):
    first, second = [], []
    excluded = {"domain": 0, "bukacek_only_missing": 0, "heos_only_missing": 0, "both_missing": 0}
    for t, kpa, y in rows:
        p = 1000 * kpa
        if not (b.T_MIN <= t <= b.T_MAX and b.P_MIN <= p <= b.P_MAX):
            excluded["domain"] += 1
            continue
        a = b.invert(p, 47484 * y)
        h = model.temperature(p, content(y))
        if a is None:
            excluded["both_missing" if h is None else "bukacek_only_missing"] += 1
        elif h is None:
            excluded["heos_only_missing"] += 1
        else:
            first.append(a - t)
            second.append(h - t)
    pairs = list(zip(first, second, strict=True))
    return dict(total=len(rows), excluded=excluded, bukacek=b.errors(first), heos=b.errors(second),
                closer_bukacek=sum(abs(a) < abs(h) for a, h in pairs),
                closer_heos=sum(abs(a) > abs(h) for a, h in pairs),
                equal=sum(abs(a) == abs(h) for a, h in pairs))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    rows = b.records(parser.parse_args().folder)
    out = {k: paired(points, LiquidDew()) for k, points in rows.items()}
    for k, expected in json.loads((HERE / "resultats.json").read_text()).items():
        if out[k]["bukacek"] != expected["temperature_k"]:
            raise ValueError(f"{k} : couverture différente du relevé de Bukacek")
    print(json.dumps(out, indent=2, allow_nan=False))
