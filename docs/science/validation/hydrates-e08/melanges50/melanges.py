"""Offline R23 comparison on identified aqueous/gas/hydrate equilibria only."""
from collections import Counter
from dataclasses import dataclass
from itertools import product
from math import exp, fsum, nextafter
from pathlib import Path
import argparse
import json
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[4] / "scripts/hydrates-e08"))
import equilibrium as e08

SOURCES = {10: (8, "Ohgaki", 31), 337: (112, "Seo", 26), 970: (269, "Seo", 16)}
LOW, HIGH = 273.49, 283.0
STRESS = 0.01  # absolute mole fraction, not an experimental uncertainty


@dataclass(frozen=True)
class Point:
    row: int
    t: float
    dt: float
    p: float  # kPa absolute
    dp: float
    y: float  # gas-phase CO2

    @property
    def kind(self):
        return "mixture" if 0 < self.y < 1 else "pure"


def extract(dataset, reference):
    ref, author, size = SOURCES[dataset["dsetid"]]
    if (dataset["refid"] != ref or reference["refid"] != ref
            or not reference["author_list"][0]["fullnm"].startswith(author + ",")
            or len(dataset["GHTP"]) != size
            or sorted(dataset["GHPhaseList"]) != ["A", "G", "GH"]
            or sorted((c["cid"], c["preferred_name"]) for c in dataset["GHSample"])
            != [(4, "water"), (15, "methane"), (66, "carbon dioxide")]):
        raise ValueError("unexpected experiment")
    result = []
    for i, row in enumerate(dataset["GHTP"], 1):
        frac, = row["GHComposition"]
        if (row["GHProp"] is not None or frac["phase"] != "G" or frac["cid"] != 66
                or frac["sname"] != "carbon dioxide" or frac["cmpvcode"] != "XF"
                or frac["uncert"] is not None):
            raise ValueError("unexpected property or composition basis")
        x = Point(i, row["temperature"], row["temp_uncert"], row["pressure"],
                  row["press_uncert"], frac["value"])
        if (not all(map(e08.number, (x.p, x.dp, x.t, x.dt, x.y))) or not 0 <= x.y <= 1
                or not x.p > x.dp > 0 or not x.t > x.dt > 0):
            raise ValueError("invalid measurement")
        widths = (.01, 5) if dataset["dsetid"] == 10 else (.1, 10)
        if (x.dt, x.dp) != widths:
            raise ValueError("unexpected archived pressure or temperature uncertainty")
        result.append(x)
    return result


def shared_rows(primary, other):
    indices = []
    for x in other:
        i, = (v.row for v in primary if (x.t, x.p, x.y) == (v.t, v.p, v.y))
        indices.append(i)
    if len(set(indices)) != len(indices):
        raise ValueError("ambiguous overlap")
    return indices


def blend(ch4, co2, y):
    if (not all(map(e08.number, (ch4, co2, y))) or not 0 <= y <= 1
            or min(ch4, co2) <= 0):
        raise ValueError("invalid pure pressure or gas composition")
    return 1 / ((1 - y) / ch4 + y / co2)


def pressure(t, y):
    """Kastanidis et al. (2024), Table 1, H-Lw-V branch, in kPa."""
    if not e08.number(t) or not LOW <= t < HIGH:
        raise ValueError("outside comparison temperatures")
    return blend(exp(38.9803 - 8533.80 / t), exp(44.5776 - 10245.010 / t), y)


def inverse(p, y):
    """Temperature at nominal pressure, given a fixed equilibrium gas fraction."""
    if not e08.number(p) or p <= 0:
        raise ValueError("invalid pressure")
    lo, hi = LOW, nextafter(HIGH, LOW)
    if not pressure(lo, y) <= p <= pressure(hi, y):
        return None
    for _ in range(48):
        mid = (lo + hi) / 2
        if pressure(mid, y) < p:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


def sensitivity(x, dy, anchors=None):
    """Extrema including measurement widths. Anchors share the isotherm."""
    if not e08.number(dy) or dy < 0:
        raise ValueError("invalid perturbation")
    ys = x.y - dy, x.y + dy
    if anchors is None:
        values = [pressure(t, y) for t, y in product((x.t - x.dt, x.t + x.dt), ys)]
    else:
        m, c = anchors
        if (m.y, c.y, m.t, c.t) != (0, 1, x.t, x.t):
            raise ValueError("pure pressures must be at the same temperature")
        values = [blend(pm, pc, y) for pm, pc, y in product(
            (m.p - m.dp, m.p + m.dp), (c.p - c.dp, c.p + c.dp), ys)]
    return [min(values) - (x.p + x.dp), max(values) - (x.p - x.dp)]


def diagnostics(x, model):
    row = dict(pressure_pa_abs=x.p * 1000, pressure_uncertainty_pa=x.dp * 1000,
               temperature_k=x.t, temperature_uncertainty_k=x.dt,
               dry_mole_fractions={"CH4": 1 - x.y, "CO2": x.y}, aqueous_phase="pure_water",
               dew_pressure_pa_abs=x.p * 1000, water_dew_point_k=283.8,
               dew_point_uncertainty_k=0.1, humidity_source="synthetic R23")
    real = e08.diagnose(row, model)
    if real != {"hydrate": "indeterminate", "free_water": "indeterminate",
                "reason": "unsupported_composition"}:
        raise ValueError("E08 mixture refusal missing")
    forced = e08.diagnose({**row, "dry_mole_fractions": {"CH4": 1.0}}, model)
    return {"composition": real["reason"], "forced_ch4": forced.get("reason", forced["hydrate"])}


def evaluate(x, model, anchors=None):
    result = {"row": x.row, "kind": x.kind}
    if x.kind == "mixture":
        result.update(diagnostics(x, model))
    if x.t - x.dt < LOW or x.t + x.dt >= HIGH:
        return {**result, "excluded": "low_T" if x.t - x.dt < LOW else "high_T"}
    p = pressure(x.t, x.y)
    t = inverse(x.p, x.y)
    result.update(error_kpa=p - x.p, error_pct=100 * (p - x.p) / x.p,
                  error_k=None if t is None else t - x.t,
                  range_kpa=sensitivity(x, 0))
    if x.kind == "mixture":
        result["stress_kpa"] = sensitivity(x, STRESS)
        if anchors:
            m, c = anchors
            result.update(anchored_error_kpa=blend(m.p, c.p, x.y) - x.p,
                          anchored_range_kpa=sensitivity(x, 0, anchors),
                          anchored_stress_kpa=sensitivity(x, STRESS, anchors))
    return result


def stats(rows, field):
    vals = [r[field] for r in rows if r.get(field) is not None]
    if not vals:
        return {"n": 0}
    return {"n": len(vals), "bias": fsum(vals) / len(vals),
            "mae": fsum(map(abs, vals)) / len(vals), "max_abs": max(map(abs, vals))}


def summarize(rows, kind):
    selected = [r for r in rows if r["kind"] == kind]
    summary = {"total": len(selected), "excluded": Counter(
        r["excluded"] for r in selected if "excluded" in r)}
    if kind == "mixture":
        summary.update(composition=Counter(r["composition"] for r in selected),
                       forced_ch4=Counter(r["forced_ch4"] for r in selected))
    for field in ("error_kpa", "error_pct", "error_k", "anchored_error_kpa"):
        if any(field in r for r in selected):
            summary[field] = stats(selected, field)
    for field in ("range_kpa", "stress_kpa", "anchored_range_kpa", "anchored_stress_kpa"):
        intervals = [r[field] for r in selected if field in r]
        if intervals:
            summary[field] = Counter("high" if a > 1e-8 else "low" if b < -1e-8 else "overlap"
                                     for a, b in intervals)
    return summary


def rounded(value):
    if isinstance(value, dict):
        return {key: rounded(item) for key, item in value.items()}
    if isinstance(value, list):
        return [rounded(item) for item in value]
    return round(value, 6) if isinstance(value, float) else value


def run(cache):
    model, _ = e08.load(cache)
    data = e08.verified(cache, "dataset_jsons.json", False)
    refs = e08.verified(cache, "references_jsons.json", False)
    series = {}
    for key, (refid, _, _) in SOURCES.items():
        d, = (d for d in data if d["dsetid"] == key)
        ref, = (r for r in refs if r["refid"] == refid)
        series[key] = extract(d, ref)
    report = {"source_sha256": e08.DIGESTS, "rows_970_in_337": shared_rows(series[337], series[970]),
              "temperature_k_lower_inclusive": LOW, "temperature_k_upper_exclusive": HIGH,
              "co2_stress": STRESS, "experiments": {}}
    m, = (v for v in series[10] if v.y == 0)
    c, = (v for v in series[10] if v.y == 1)
    for key in (10, 337):
        rows = [evaluate(x, model, (m, c) if key == 10 else None) for x in series[key]]
        report["experiments"][str(key)] = {
            "mixture": summarize(rows, "mixture"), "pure": summarize(rows, "pure"), "rows": rows}
    return rounded(report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    try:
        report = run(parser.parse_args().cache)
    except (OSError, KeyError, TypeError, ValueError) as error:
        parser.error(str(error))
    print(json.dumps(report, indent=2, sort_keys=True, allow_nan=False))
