import json
import math
import statistics
import sys
from collections import Counter

from comparaison import check, data
from lecture import lignes


def flows(k):
    vals = {}
    for j, r in lignes(2, k):
        if j > 1 and r["G"] == "Simone" and r["D"] == "M":
            check(r["F"] == "MW" and r["C"] not in vals, "débit")
            vals[r["C"]] = float(r["E"])
    return vals


def rows():
    cases = data()
    for i in [1, 2]:
        cover = dict(lignes(i, 0))
        check(all(cover[j]["H"] == "Nikuradze" for j in [15, 16]), "frottement")
    fa, fb = flows(3), flows(2)
    for name in sorted(cases[3]["ANM3"]):
        a, b = name.split("^")
        p, q = [(cases[3]["P"][i] + 1.01325) * 1e5 for i in [a, b]]
        x, y = [(cases[2]["P"][i] + 1.01325) * 1e5 for i in [a, b]]
        reason = (
            "débit faible"
            if abs(fa[name]) < 1.0
            else "chute faible"
            if abs(p - q) < 100
            else "sens incompatible"
            if fa[name] * (p - q) < 0
            else None
        )
        yield dict(id=name, p=p, q=q, x=x, fa=fa[name], fb=fb[name]), y, reason


def stats(errors):
    s = sorted(errors, key=lambda e: e[1])
    return dict(
        n=len(s),
        median_pa=statistics.median(v for _, v in s),
        p95_pa=s[math.ceil(0.95 * len(s)) - 1][1],
        mae_pa=statistics.mean(v for _, v in s),
        worst=s[-1],
    )


def score(path):
    checked = list(rows())
    rejects = Counter(reason for _, _, reason in checked if reason)
    accepted = [(row, y) for row, y, reason in checked if not reason]
    failed = []
    ready = []
    with open(path) as output:
        for (row, y), line in zip(accepted, output, strict=True):
            r = json.loads(line)
            check(r["id"] == row["id"], "identifiant")
            if r["pred"] is None:
                failed.append(row["id"])
                continue
            check(
                1e5 <= r["pred"] <= 15e6 and abs(row["q"] - r["replay"]) < 0.01, "rejeu"
            )
            ready.append(
                (
                    row["id"],
                    abs(r["pred"] - y),
                    abs((row["x"] - row["p"] + row["q"]) - y),
                    abs(row["fb"] - row["fa"]) >= 0.1 * abs(row["fa"]),
                    row["fa"] * row["fb"] < 0,
                )
            )

    def report(s):
        return dict(
            gazflow=stats([(r[0], r[1]) for r in s]),
            same_drop=stats([(r[0], r[2]) for r in s]),
            reversed_flow=sum(r[4] for r in s),
        )

    return dict(
        total=len(checked),
        omitted=rejects,
        failed=failed,
        all=report(ready),
        changed=report([r for r in ready if r[3]]),
    )


if __name__ == "__main__":
    if len(sys.argv) == 1:
        for point, _, reason in rows():
            if not reason:
                print(json.dumps(point, allow_nan=False))
    else:
        print(
            json.dumps(
                score(sys.argv[1]), allow_nan=False, indent=2, ensure_ascii=False
            )
        )
