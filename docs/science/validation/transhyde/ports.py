import json
import math
import statistics
import sys

from comparaison import check, data


def inputs(cases):
    for k, c in cases.items():
        for name in sorted(c["ANM3"]):
            nodes = name.split("^")
            yield dict(
                id=f"{k}:{name}",
                p=[(c["P"][n] + 1.01325) * 1e5 for n in nodes],
                t=[273.15 + c["T"][n] for n in nodes],
            )


def score(cases, path, anchor=3, targets=(2, 5)):
    rows = {}
    with open(path) as output:
        for i, line in zip(inputs(cases), output, strict=True):
            r = json.loads(line)
            check(i["id"] == r["id"] and r["id"] not in rows, "clé")
            check(
                all(math.isfinite(r[k]) and r[k] > 0 for k in ("ports", "uniform")),
                "masse",
            )
            rows[r["id"]] = r
    results = []
    for k in targets:
        for v in ["uniform", "ports"]:
            obs = cases[k]["ANM3"]
            details = []
            for name in obs:
                est = (
                    cases[anchor]["ANM3"][name]
                    * rows[f"{k}:{name}"][v]
                    / rows[f"{anchor}:{name}"][v]
                )
                details.append(
                    dict(
                        name=name,
                        delta_nm3=(est - obs[name]) * 1e6,
                        error_pct=100 * (est / obs[name] - 1),
                    )
                )
            total = math.fsum(obs.values())
            vals = [abs(r["error_pct"]) for r in details]
            results.append(
                dict(
                    case=k,
                    law=v,
                    n=len(vals),
                    observed_million_nm3=total,
                    estimated_million_nm3=total
                    + math.fsum(r["delta_nm3"] for r in details) / 1e6,
                    weighted_abs_pct=math.fsum(abs(r["delta_nm3"]) for r in details)
                    * 1e-4
                    / total,
                    median_pct=statistics.median(vals),
                    p95_pct=sorted(vals)[math.ceil(0.95 * len(vals)) - 1],
                    worst=sorted(
                        details, key=lambda a: abs(a["error_pct"]), reverse=True
                    )[:5],
                    max_nm3=max(details, key=lambda a: abs(a["delta_nm3"])),
                    hot=[
                        r
                        for r in details
                        if any(
                            abs(cases[k]["T"][i] - 10) > 0.001
                            for i in r["name"].split("^")
                        )
                    ],
                )
            )
    return results


if __name__ == "__main__":
    cases = data()
    if len(sys.argv) == 1:
        for x in inputs(cases):
            print(json.dumps(x, allow_nan=False))
    else:
        print(json.dumps(score(cases, sys.argv[1]), allow_nan=False, indent=2))
