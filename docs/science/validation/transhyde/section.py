"""Diagnostic après observation du résidu du cas 4, sans modifier la prédiction."""

import json
import math
from pathlib import Path

from comparaison import check, collect, data
from lecture import lignes


def run():
    data()
    tables = {}
    for k in (1, 4):
        c = collect(k)
        records = {}
        for j, r in lignes(2, k):
            if j == 1 or r["G"] != "Simone":
                continue
            if r["D"] in ("M", "V", "ANM3") and r["C"] in c["ANM3"]:
                check(
                    r["F"] == dict(M="MW", V="m/s", ANM3="mil. Nm3")[r["D"]], "unités"
                )
                key = r["C"]
            elif r["D"] == "CV":
                check(r["F"] == "kWh/m3", "CV")
                key = r["B"]
            else:
                continue
            check(r["D"] not in records.setdefault(key, {}), "doublon")
            records[key][r["D"]] = (float(r["E"]), j)
        tables[k] = records
    rho = {
        r["id"]: r["ports"]
        for r in map(json.loads, Path("papay1.jsonl").read_text().splitlines())
    }
    vals = {}
    for key in c["ANM3"]:
        row = {}
        for k, r in tables.items():
            n = r[key]
            if (
                "M" not in n
                or "V" not in n
                or abs(n["M"][0]) < 1.0
                or abs(n["V"][0]) < 0.01
            ):
                continue
            i, j = key.split("^")
            cv = r[i]["CV"][0]
            check(abs(cv - r[j]["CV"][0]) < 1e-5, "CV non uniforme")
            d = rho[f"{k}:{key}"]
            row[k] = dict(
                area_proxy=abs(n["M"][0] / n["V"][0]) / cv / d,
                volume_proxy=n["ANM3"][0] / d,
                rows={f: n[f][1] for f in ["M", "V", "ANM3"]},
            )
        if len(row) == 2:
            area = row[4]["area_proxy"] / row[1]["area_proxy"]
            volume = row[4]["volume_proxy"] / row[1]["volume_proxy"]
            vals[key] = dict(
                area_ratio=area,
                diameter_ratio=math.sqrt(area),
                volume_ratio=volume,
                length_ratio=volume / area,
                details=row,
            )
    top = sorted(vals, key=lambda i: abs(vals[i]["area_ratio"] - 1), reverse=True)
    return dict(
        n=len(vals),
        abs_over_one_pct=sum(abs(v["area_ratio"] - 1) > 0.01 for v in vals.values()),
        worst={key: vals[key] for key in top[:2]},
    )


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, allow_nan=False))
