import hashlib
import json
import math
import statistics
import sys
from pathlib import Path

from lecture import lignes

HERE = Path(__file__).resolve().parent


def check(ok, why):
    if not ok:
        raise ValueError(why)


def collect(k):
    vals = {}
    for j, r in lignes(2, k):
        if j == 1 or r["G"] != "Simone":
            continue
        field = r["D"]
        unit = {
            "P": "barg",
            "PI": "barg",
            "PD": "barg",
            "ANM3": "mil. Nm3",
            "T": "Celsius",
        }.get(field)
        if not unit:
            continue
        name = r["B"] if field in ("T", "P") else r["C"]
        check(
            name and r["F"] == unit and name not in vals.setdefault(field, {}),
            (k, j, field),
        )
        vals[field][name] = float(r["E"])
        check(math.isfinite(vals[field][name]), "non fini")
    check(len(vals["P"]) == 2130 and len(vals["ANM3"]) == 1691, "effectifs")
    for name, value in vals["ANM3"].items():
        i, j = name.split("^")
        check(
            value > 0
            and vals["P"][i] == vals["PI"][name]
            and abs(vals["P"][j] - vals["P"][i] + vals["PD"][name]) < 1e-5,
            name,
        )
    return vals


def data():
    for k, h in enumerate(
        (
            "45f08a07b0afad6223d15553de61e71e17203531888698c88c6b2e9bbbc0e711",
            "2c747045ec40bff668ec4668d6dfc9e7619d02c8054a041f68d7de13db132da4",
        ),
        1,
    ):
        path = HERE / f"1-s2.0-S2949821X26001195-mmc{k}.xlsx"
        check(hashlib.sha256(path.read_bytes()).hexdigest() == h, str(path))
        info = dict(lignes(k, 0))
        for case in (2, 3, 5):
            row = info[13 + case]
            check(
                row["B"] == f"Case_{case}"
                and row["G"] == "GERG-2008"
                and row["D"] == "2045",
                "conditions",
            )
    cases = {k: collect(k) for k in (3, 2, 5)}
    check(
        all(c["ANM3"].keys() == cases[3]["ANM3"].keys() for c in cases.values()),
        "conduites",
    )
    return cases


def make(cases):
    for k, c in cases.items():
        for name in sorted(c["ANM3"]):
            i, j = name.split("^")
            for variant in ("gerg", "arithmetic", "temperature", "onebar"):
                atm = 1.0 if variant == "onebar" else 1.01325
                a, b = (1e5 * (c["P"][x] + atm) for x in (i, j))
                p = (
                    (a + b) / 2
                    if variant == "arithmetic"
                    else 2 / 3 * (a + b - a * b / (a + b))
                )
                t = (
                    273.15 + (c["T"][i] + c["T"][j]) / 2
                    if variant == "temperature"
                    else 283.15
                )
                yield dict(
                    id=f"{k}:{variant}:{name}",
                    pressure_pa_abs=p,
                    temperature_k=t,
                    x_h2=1.0,
                )


def assess(cases, path):
    rho = {}
    with open(path) as output:
        for point, line in zip(make(cases), output, strict=True):
            r = json.loads(line)
            key = point["id"]
            val = r["density_kg_m3"]
            check(
                key == r["id"] and key not in rho and math.isfinite(val) and val > 0,
                key,
            )
            rho[key] = val
            if ":gerg:" in key:
                rho[key.replace(":gerg:", ":ideal:")] = (
                    point["pressure_pa_abs"] / point["temperature_k"]
                )
    results = []
    for k in (2, 5):
        c = cases[k]
        truth = c["ANM3"]
        total = math.fsum(truth.values())
        for v in ("gerg", "ideal", "arithmetic", "temperature", "onebar"):
            estimates = {
                i: cases[3]["ANM3"][i] * rho[f"{k}:{v}:{i}"] / rho[f"3:{v}:{i}"]
                for i in truth
            }
            delta = {i: estimates[i] - truth[i] for i in truth}
            rel = {i: 100 * abs(delta[i]) / truth[i] for i in truth}
            worst = max(rel, key=rel.get)
            hot = [
                i
                for i in truth
                if any(abs(c["T"][x] - 10) > 0.001 for x in i.split("^"))
            ]
            results.append(
                dict(
                    case=k,
                    law=v,
                    n=len(rel),
                    observed_million_nm3=total,
                    estimated_million_nm3=math.fsum(estimates.values()),
                    signed_pct=100 * math.fsum(delta.values()) / total,
                    weighted_abs_pct=100 * math.fsum(map(abs, delta.values())) / total,
                    median_pct=statistics.median(rel.values()),
                    p95_pct=sorted(rel.values())[math.ceil(0.95 * len(rel)) - 1],
                    max_pct=rel[worst],
                    worst=worst,
                    hot={i: rel[i] for i in hot},
                )
            )
    return results


if __name__ == "__main__":
    cases = data()
    if len(sys.argv) == 1:
        for x in make(cases):
            print(json.dumps(x, allow_nan=False))
    else:
        print(json.dumps(assess(cases, sys.argv[1]), allow_nan=False, indent=2))
