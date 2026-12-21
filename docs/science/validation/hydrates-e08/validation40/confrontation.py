"""Confrontation hors ligne de la frontière triphasée E08 avec deux séries publiées."""
import argparse
from dataclasses import dataclass, replace
from decimal import Decimal
import json
from pathlib import Path
import sys


HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[4] / "scripts/hydrates-e08"))
import equilibrium as e08


@dataclass(frozen=True)
class Measurement:
    row: int
    p: Decimal
    up: Decimal
    t: Decimal
    ut: Decimal

    @classmethod
    def from_point(cls, point):
        return cls(point.index, *(Decimal(str(value)) for value in (point.p, point.up, point.t, point.ut)))


def archives(cache):
    model, report = e08.load(cache)
    datasets = e08.verified(cache, "dataset_jsons.json", False)
    dickens, = (dataset for dataset in datasets if dataset["dsetid"] == 39)
    maekawa, = (dataset for dataset in datasets if dataset["dsetid"] == 352)
    if (maekawa["refid"] != 115
            or set(maekawa["GHPhaseList"]) != {"A", "G", "GH"}
            or len(maekawa["GHTP"]) != 111):
        raise ValueError("Jeu 352 inattendu")
    pure = {
        (15, 15, "XF", "G", 1), (17, 17, "XF", "G", 0), (151, 151, "WF", "A", 0),
    }
    selected = []
    for index, row in enumerate(maekawa["GHTP"], 1):
        composition = {
            (c["cid"], c["cidref"], c["cmpvcode"], c["phase"], c["value"])
            for c in row["GHComposition"]
        }
        if composition == pure:
            if len(row["GHComposition"]) != 3 or row["GHProp"] is not None:
                raise ValueError("Coordonnées de Maekawa inattendues")
            selected.append(dict(row, GHComposition=[]))
    if selected != [dict(row, GHComposition=[]) for row in maekawa["GHTP"][:30]]:
        raise ValueError("Bloc méthane et eau pure inattendu")
    binary = dict(maekawa, GHTP=selected, GHSample=[
        c for c in maekawa["GHSample"] if c["cid"] in (4, 15)
    ])
    sources = {
        "dickens_quinby_hunt_1994": (e08.extract(dickens, 18, 7), 5_000),
        "maekawa_2001": (e08.extract(binary, 115, 30), 50_000),
    }
    return model, report, sources


def interpolate(curve, x):
    for (x0, y0), (x1, y1) in zip(curve, curve[1:]):
        if x0 <= x <= x1:
            return y0 + (x - x0) * (y1 - y0) / (x1 - x0)
    return None


def residual(points, sample, axes):
    x, ux, y, uy = axes
    nominal = [(getattr(point, x), getattr(point, y)) for point in points]
    higher = [(getattr(point, x) - getattr(point, ux),
               getattr(point, y) + getattr(point, uy)) for point in points]
    lower = [(getattr(point, x) + getattr(point, ux),
              getattr(point, y) - getattr(point, uy)) for point in points]
    for curve in (nominal, higher, lower):
        if any(x0 >= x1 or y0 >= y1 for (x0, y0), (x1, y1) in zip(curve, curve[1:])):
            raise ValueError("Appuis non strictement croissants")
    at, halfwidth = getattr(sample, x), getattr(sample, ux)
    observed, uncertainty = getattr(sample, y), getattr(sample, uy)
    estimate = interpolate(nominal, at)
    # The conservative common domain covers both ends for every allowed curve.
    covered = lower[0][0] <= at - halfwidth and at + halfwidth <= higher[-1][0]
    interval = None
    if covered:
        lo = interpolate(lower, at - halfwidth) - (observed + uncertainty)
        hi = interpolate(higher, at + halfwidth) - (observed - uncertainty)
        interval = [lo, hi]
    return {
        "estimate": estimate,
        "nominal": None if estimate is None else estimate - observed,
        "interval": interval,
        "compatible": None if interval is None else interval[0] <= 0 <= interval[1],
    }


def inversions(points, witness):
    conflicts = []
    for point in points:
        if witness.p + witness.up < point.p - point.up and point.t + point.ut < witness.t - witness.ut:
            conflicts.append({"support_row": point.row, "witness_at_lower_pressure": True,
                              "temperature_gap_k": witness.t - witness.ut - point.t - point.ut,
                              "pressure_gap_pa": point.p - point.up - witness.p - witness.up})
        if point.p + point.up < witness.p - witness.up and witness.t + witness.ut < point.t - point.ut:
            conflicts.append({"support_row": point.row, "witness_at_lower_pressure": False,
                              "temperature_gap_k": point.t - point.ut - witness.t - witness.ut,
                              "pressure_gap_pa": witness.p - witness.up - point.p - point.up})
    return conflicts


def evaluate(model, points, point):
    sample = Measurement.from_point(point)
    p, up, t, ut = sample.p, sample.up, sample.t, sample.ut
    excluded = [index for index, (lo, hi) in enumerate(model.conflicts, 1)
                if not (e08.below(float(p + up), lo) or e08.below(hi, float(p - up)))]
    band = e08.bracket(model.points, float(p), float(up))
    tr = residual(points, sample, ("p", "up", "t", "ut"))
    pr = residual(points, sample, ("t", "ut", "p", "up"))
    enclosure = None
    if band is not None:
        if abs(tr["estimate"] - Decimal(str(band.interpolated_k))) > Decimal("1e-10"):
            raise ValueError("L'interpolation décimale diverge de l'interpolation E08")
        enclosure = {
            "rows": [band.left.index, band.right.index],
            "bracket_k": [band.low_k, band.high_k],
            "compatible": not (e08.below(float(t + ut), band.low_k)
                               or e08.below(band.high_k, float(t - ut))),
        }
    if tr["estimate"] is None:
        scope = "outside_nominal_pressure"
    elif band is None:
        scope = "pressure_interval_not_bracketed"
    elif excluded:
        scope = "excluded_pressure"
    else:
        scope = "covered_pressure"
    return {
        "row": sample.row, "pressure_pa_abs": p, "pressure_halfwidth_pa": up,
        "temperature_k": t, "temperature_halfwidth_k": ut, "scope": scope,
        "intersected_exclusions": excluded, "e08_enclosure": enclosure,
        "temperature_residual_k": tr, "pressure_residual_pa": pr,
        "resolved_inversions": inversions(points, sample),
    }


def statistics(values):
    return {"count": len(values), "bias": sum(values) / len(values),
            "mae": sum(map(abs, values)) / len(values), "max_abs": max(map(abs, values))} if values else {"count": 0}


def summarize(rows):
    groups = {scope: [row for row in rows if row["scope"] == scope] for scope in (
        "covered_pressure", "excluded_pressure", "outside_nominal_pressure", "pressure_interval_not_bracketed",
    )}
    report = {}
    for scope, selected in groups.items():
        bounded = [row for row in selected if row["e08_enclosure"] is not None]
        residuals = {}
        for direction in ("temperature_residual_k", "pressure_residual_pa"):
            values = [row[direction] for row in selected]
            residuals[direction] = {
                **statistics([value["nominal"] for value in values if value["nominal"] is not None]),
                "sensitivity_outliers": [row["row"] for row in selected if row[direction]["compatible"] is False],
                "sensitivity_count": sum(value["compatible"] is not None for value in values),
            }
        report[scope] = {
            "rows": [row["row"] for row in selected],
            "monotone_outliers": [row["row"] for row in bounded if not row["e08_enclosure"]["compatible"]],
            "inversion_rows": [row["row"] for row in selected if row["resolved_inversions"]],
            "inversion_pairs": sum(len(row["resolved_inversions"]) for row in selected),
            **residuals,
        }
    return report


def series_report(model, points, rows, rounding_pressure_pa):
    results = {}
    for name, transformation in (
        ("published", lambda p: p),
        ("with_extra_rounding", lambda p: replace(p, up=p.up + rounding_pressure_pa, ut=p.ut + 0.05)),
        ("pressure_plus_one_atmosphere", lambda p: replace(p, p=p.p + 101_325)),
    ):
        full = [evaluate(model, points, transformation(point)) for point in rows]
        results[name] = {"summary": summarize(full), "rows": full}
    return results


def run(cache):
    model, reference, sources = archives(cache)
    points = tuple(Measurement.from_point(point) for point in model.points)
    return {
        "schema": "gazflow-e08-external-validation/v1",
        "model_reference": reference,
        "witnesses": {
            name: series_report(model, points, rows, rounding)
            for name, (rows, rounding) in sources.items()
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    args = parser.parse_args()
    print(json.dumps(run(args.cache), indent=2, allow_nan=False, default=float))


if __name__ == "__main__":
    main()
