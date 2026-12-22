"""SRD 156 comparison of CH4/CO2 dissociation pressures. No operational output."""
from collections import Counter
from itertools import product
from math import nextafter
from pathlib import Path
import argparse
import json
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "melanges50"))
import melanges as old
import equilibrium as e08
import mixture as mix

SERIES = {425: (137, 17, "Unruh", 66), 547: (161, 4, "Servio", 15),
          548: (161, 13, "Servio", 15)}
GROUPS = {"Ohgaki": (10,), "Seo": (337,), "Unruh": (425,), "Servio": (547, 548)}
METHODS = ("harmonic", "cages", "cages_holder")


def extract(dataset, reference):
    key = dataset["dsetid"]
    if key in old.SOURCES:
        return old.extract(dataset, reference)
    ref, size, author, cid = SERIES[key]
    if (dataset["refid"] != ref or reference["refid"] != ref
            or not reference["author_list"][0]["fullnm"].startswith(author + ",")
            or len(dataset["GHTP"]) != size
            or sorted(dataset["GHPhaseList"]) != ["A", "G", "GH"]
            or sorted((c["cid"], c["preferred_name"]) for c in dataset["GHSample"])
            != [(4, "water"), (15, "methane"), (66, "carbon dioxide")]):
        raise ValueError("unexpected experiment")
    rows = []
    for i, row in enumerate(dataset["GHTP"], 1):
        frac, = row["GHComposition"]
        value = frac["value"]
        if (row["GHProp"] is not None or frac["phase"] != "G" or frac["cid"] != cid
                or frac["sname"] != ("methane" if cid == 15 else "carbon dioxide")
                or frac["cmpvcode"] != "XF" or frac["uncert"] is not None
                or not e08.number(value) or not 0 < value < 1):
            raise ValueError("unexpected property or gas fraction")
        dt, dp = row["temp_uncert"], row["press_uncert"]
        if (dt, dp) != ((None, None) if key == 425 else (0.1, 0.25)):
            raise ValueError("unexpected uncertainty")
        t, p = row["temperature"], row["pressure"]
        if not (e08.number(t) and t > 0 and e08.number(p) and p > 0):
            raise ValueError("unexpected temperature or pressure")
        # No uncertainty in 425: nominal temperature selection only.
        rows.append(old.Point(i, t, dt or 0, p, dp or 0, 1-value if cid == 15 else value))
    return rows


def load(cache):
    data = e08.verified(cache, "dataset_jsons.json", False)
    refs = e08.verified(cache, "references_jsons.json", False)
    selected = [d for d in data if sorted(d["GHPhaseList"]) == ["A", "G", "GH"]
                and sorted(c["cid"] for c in d["GHSample"]) == [4, 15, 66]]
    if sorted(d["dsetid"] for d in selected) != sorted([*SERIES, *old.SOURCES]):
        raise ValueError("unexpected set of binary experiments")
    series = {}
    for d in selected:
        ref, = (r for r in refs if r["refid"] == d["refid"])
        series[d["dsetid"]] = extract(d, ref)
    return series


def pressure(method, t, y):
    if method == "harmonic":
        return old.pressure(t, y)
    if method == "cages":
        return mix.pressure(t, y)
    if method == "cages_holder":
        return mix.pressure(t, y, (old.pressure(t, 0), old.pressure(t, 1)))
    raise ValueError("unknown variant")


def inverse(method, p, y):
    lo, hi = old.LOW, nextafter(old.HIGH, old.LOW)
    a, b = pressure(method, lo, y), pressure(method, hi, y)
    if a is None or b is None or not a <= p <= b:
        return None
    for _ in range(36):
        mid = (lo + hi) / 2
        value = pressure(method, mid, y)
        if value is None or not a < value < b:
            raise ValueError("temperature inversion failed")
        if value < p:
            lo, a = mid, value
        else:
            hi, b = mid, value
    return (lo + hi) / 2


def anchored(method, x, anchors):
    m, c = anchors
    if (m.t, c.t, m.y, c.y) != (x.t, x.t, 0., 1.):
        raise ValueError("incorrect pure references")

    def calc(pm, pc, y):
        return old.blend(pm, pc, y) if method == "harmonic" else mix.pressure(x.t, y, (pm, pc))

    errors = [calc(pm, pc, y) - p for pm, pc, y, p in product(
        (m.p-m.dp, m.p+m.dp), (c.p-c.dp, c.p+c.dp), (x.y-old.STRESS, x.y+old.STRESS),
        (x.p-x.dp, x.p+x.dp))]
    return {"anchored_error_kpa": calc(m.p, c.p, x.y)-x.p,
            "anchored_corner_kpa": [min(errors), max(errors)]}


def evaluate(key, x, anchors):
    row = {"dataset": key, "row": x.row, "kind": x.kind}
    if x.t-x.dt < old.LOW or x.t+x.dt >= old.HIGH:
        return {**row, "excluded": "low_T" if x.t-x.dt < old.LOW else "high_T"}
    for method in METHODS:
        p = pressure(method, x.t, x.y)
        t = inverse(method, x.p, x.y)
        row[method] = {"error_kpa": None if p is None else p-x.p,
                       "error_pct": None if p is None else 100*(p-x.p)/x.p,
                       "error_k": None if t is None else t-x.t}
        if key == 10 and x.kind == "mixture" and method != "cages":
            row[method].update(anchored(method, x, anchors))
    return row


def summarize(rows, kind):
    selected = [r for r in rows if r["kind"] == kind]
    summary = {"total": len(selected), "excluded": Counter(
        r["excluded"] for r in selected if "excluded" in r)}
    for method in METHODS:
        points = [r[method] for r in selected if method in r]
        stats = {k: old.stats(points, k) for k in ("error_kpa", "error_k", "error_pct")}
        if points and "anchored_error_kpa" in points[0]:
            stats["anchored_error_kpa"] = old.stats(points, "anchored_error_kpa")
            stats["corner_signs"] = Counter("high" if a > 0 else "low" if b < 0 else "both"
                                            for a, b in (p["anchored_corner_kpa"] for p in points))
        summary[method] = stats
    return summary


def run(cache):
    series = load(cache)
    report = {"source_sha256": e08.DIGESTS, "rows_970_in_337": old.shared_rows(series[337], series[970]),
              "nominal_only": [425], "experiments": {}}
    m, = (v for v in series[10] if v.y == 0)
    c, = (v for v in series[10] if v.y == 1)
    for author, keys in GROUPS.items():
        rows = [evaluate(key, point, (m, c)) for key in keys for point in series[key]]
        summary = {"mixture": summarize(rows, "mixture"), "rows": rows}
        if any(r["kind"] == "pure" for r in rows):
            summary["pure"] = summarize(rows, "pure")
        report["experiments"][author] = summary
    return old.rounded(report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    try:
        report = run(parser.parse_args().cache)
    except (OSError, KeyError, TypeError, ValueError) as error:
        parser.error(str(error))
    print(json.dumps(report, indent=2, sort_keys=True, allow_nan=False))
