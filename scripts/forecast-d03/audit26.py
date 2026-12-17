"""Recompute the forecasts, intervals, scores and refusal gates independently of evaluate26."""
import argparse
from collections import Counter, deque
import csv
from datetime import UTC, date, datetime, timedelta
from functools import lru_cache
import gzip
from hashlib import sha256
import json
from math import ceil, fsum, isclose, isfinite
from pathlib import Path
from statistics import median
import sys

from protocol26 import METHOD, SEED, START, STOP, ZONE, inputs

HOUR = timedelta(hours=1)
DAY = 24 * HOUR
FIELDS = ("scenario series method issue_utc local_date actual received_utc point input_utc "
          "baseline_low baseline_high baseline_receipt_utc adaptive_low adaptive_high "
          "adaptive_receipt_utc scale_mwh level_bp normalized_count updates").split()


def midnight(day):
    return datetime(day.year, day.month, day.day, tzinfo=ZONE).astimezone(UTC)


def kind(day):
    if (day.month, day.day) in {(1, 1), (5, 1), (5, 8), (7, 14), (8, 15), (11, 1),
                                (11, 11), (12, 25)}:
        return 2
    return int(day.weekday() > 4)


def reference(base, method, scenario, first=START, until=STOP, seed=SEED):
    """Direct calendar lookup and chronological lists, with fresh sorting for each quantile."""
    observations = {}
    local = {}
    arrivals = deque()
    for when, end, value in base:
        received = when + 2 * HOUR if scenario == "main" else end + DAY
        civil = when.astimezone(ZONE)
        key = civil.date(), civil.hour
        if key in local or received < when + HOUR or not isfinite(value) or value < 0:
            raise ValueError("Mesure ambiguë ou invalide")
        if arrivals and (when <= arrivals[-1][0] or received < arrivals[-1][1]):
            raise ValueError("Désordre inattendu des lignes")
        observations[when] = value, received
        local[key] = value, received
        arrivals.append((when, received, value, civil.hour // 6))

    @lru_cache(maxsize=256)
    def raw(stamp):
        civil = stamp.astimezone(ZONE)
        day = civil.date()
        current = kind(day)
        available = []
        for lag in range(1, 57):
            previous = day - timedelta(days=lag)
            row = local.get((previous, civil.hour))
            if row and row[1] <= stamp:
                available.append((kind(previous), *row))
        same = [x for x in available if x[0] == current]
        if len(same) < 6 and current:
            same = [x for x in available if x[0]]
        use = same if len(same) >= 6 else available
        return (median(x[1] for x in use), max(x[2] for x in use)) if len(use) >= 6 else None

    history = deque(maxlen=8)
    errors, adjusted = deque(), deque()
    saved = {}
    level, updates, last = 9000, 0, None
    start, stop, calibration = midnight(first), midnight(until), midnight(seed)
    t = calibration - 61 * DAY
    while t < stop:
        while arrivals and arrivals[0][1] <= t:
            stamp, receipt, y, section = arrivals.popleft()
            history.append((stamp, y, receipt))
            if stamp not in saved:
                continue
            estimate, scale, interval = saved.pop(stamp)
            absolute = abs(y - estimate)
            errors.append((stamp, absolute, receipt, section))
            if stamp >= calibration:
                last = receipt
                adjusted.append((stamp, absolute, section, absolute / scale if scale else None))
                if interval:
                    change = -2 if interval[0] <= y <= interval[1] else 18
                    level = min(9700, max(8000, level + change))
                    updates += 1
        for pool in (errors, adjusted):
            while pool and t - pool[0][0] > 60 * DAY:
                pool.popleft()

        value = latest = None
        if method == "persistence":
            if history:
                _, value, latest = history[-1]
        elif method == "calendar_residual":
            if (point := raw(t)) is not None:
                value, latest = point
                corrections = [(y - past[0], receipt) for s, y, receipt in history
                               if (past := raw(s)) is not None]
                if len(corrections) >= 3:
                    value = max(0., value + median(c[0] for c in corrections))
                    latest = max(latest, *(c[1] for c in corrections))
        else:
            raise ValueError("Méthode ponctuelle inconnue")
        civil = t.astimezone(ZONE)
        scale = corrected = None
        ratios = sorted(e[3] for e in adjusted if e[3] is not None)
        if len(adjusted) >= 48:
            # ceil(3n/4)-1, direct empirical upper quartile, no interpolation.
            def q75(xs, fallback=None):
                return sorted(xs)[(3 * len(xs) - 1) // 4] if len(xs) >= 48 else fallback
            whole = q75([e[1] for e in adjusted])
            cutoff, sector = t - 7 * DAY, civil.hour // 6
            recent = q75([e[1] for e in adjusted if e[0] >= cutoff], whole)
            block = q75([e[1] for e in adjusted if e[2] == sector], whole)
            scale = max(1., (whole + 2 * recent + block) / 4)
            if value is not None and len(ratios) >= 48:
                radius = scale * ratios[(level * (len(ratios) + 1) - 1) // 10000]
                corrected = max(0., value - radius), value + radius
        if value is not None:
            saved[t] = value, scale, corrected
        if t >= start:
            base_low = base_high = baseline_receipt = None
            if value is not None and len(errors) >= 48:
                radius = sorted(x[1] for x in errors)[ceil(.9 * (len(errors) + 1)) - 1]
                base_low, base_high = max(0., value - radius), value + radius
                baseline_receipt = errors[-1][2]
            actual, release = observations.get(t, (None, None))
            row = (t, civil.date(), actual, release, value, latest, base_low, base_high,
                   baseline_receipt, *(corrected or (None, None)), last, scale, level,
                   len(ratios), updates)
            yield {k: v.isoformat() if hasattr(v, "isoformat") else v
                   for k, v in zip(FIELDS[3:], row, strict=True)}
        t += HOUR


def check_row(row, expected):
    for field in FIELDS:
        value = expected[field]
        if isinstance(value, float):
            valid = row.get(field) not in ("", None) and float(row[field]) == value
        else:
            valid = row.get(field) == (str(value) if value is not None else "")
        if not valid:
            raise ValueError(f"{expected['series']} {expected['issue_utc']} diffère sur {field}")


def measure(records):
    paired = [r for r in records if all(r[x] is not None for x in
              ("point", "actual", "baseline_low", "adaptive_low"))]
    deviations = [r["point"] - r["actual"] for r in records
                  if r["actual"] is not None and r["point"] is not None]
    count = len(paired)
    values = {"issued": len(records), "labels": sum(r["actual"] is not None for r in records),
              "points": len(deviations), "paired": count,
              "mae": fsum(map(abs, deviations)) / len(deviations) if deviations else None,
              "bias": fsum(deviations) / len(deviations) if deviations else None}
    for model in ("baseline", "adaptive"):
        widths, penalties = [], []
        for row in paired:
            y, low, high = (row[k] for k in ("actual", model + "_low", model + "_high"))
            widths.append(high - low)
            penalties.append(low - y if y < low else y - high if y > high else 0.)
        values[model] = {"issued": sum(r[model + "_high"] is not None for r in records),
                         "width": fsum(widths) / count if count else None,
                         "coverage": penalties.count(0.) / count if count else None,
                         "winkler": fsum(w + p * 20 for w, p in zip(widths, penalties, strict=True))
                         / count if count else None}
    return values


def decision(records, threshold):
    expected = Counter(r["local_date"] for r in records if r["actual"] is None)
    all_rows = measure(records)
    peak = measure([r for r in records if r["actual"] is not None and r["actual"] >= threshold])
    reasons = []
    if all_rows["paired"] < 6567:
        reasons.append("support")
    if all_rows["paired"] < all_rows["labels"]:
        reasons.append("unpaired")
    if all_rows["paired"]:
        old, new = all_rows["baseline"], all_rows["adaptive"]
        if new["coverage"] < .89 or new["coverage"] > .91:
            reasons.append("coverage")
        if abs(.9 - new["coverage"]) > abs(.9 - old["coverage"]) + .0025:
            reasons.append("target_distance")
        if new["width"] > 1.05 * old["width"]:
            reasons.append("width")
        if new["winkler"] >= old["winkler"] or new["winkler"] > .995 * old["winkler"]:
            reasons.append("winkler")
    if peak["paired"] < 100:
        reasons.append("peak_support")
    if peak["paired"]:
        if peak["adaptive"]["coverage"] < .85:
            reasons.append("peak_coverage")
        if peak["adaptive"]["winkler"] > peak["baseline"]["winkler"]:
            reasons.append("peak_winkler")
    return {"peak_threshold_mwh": threshold, "all": all_rows, "peaks": peak,
            "incomplete_days": measure([r for r in records if r["local_date"] in expected]),
            "missing_hours_by_day": dict(expected), "rejections": reasons, "pass": not reasons}


def compare(expected, actual, key="preuve"):
    if isinstance(expected, dict) and isinstance(actual, dict) and set(expected) == set(actual):
        for name in expected:
            compare(expected[name], actual[name], f"{key}/{name}")
    elif isinstance(expected, float) and type(actual) in (float, int):
        if not isclose(expected, actual, rel_tol=1e-12, abs_tol=1e-12):
            raise ValueError(f"Mesure incohérente {key}")
    elif type(expected) != type(actual) or expected != actual:
        raise ValueError(f"Contenu incohérent {key}")


def tables(results):
    def fmt(x):
        return "n.d." if x is None else f"{x:.7g}"
    for scenario, group in results.items():
        print(f"\n## {scenario}\n")
        for label, cohort in (("Ensemble", "all"), ("Pointes", "peaks"),
                              ("Jours incomplets", "incomplete_days")):
            print(f"\n### {label}\n")
            print("| Série | Émissions | Cibles | Paires | MAE | Biais | Couverture D03 | "
                  "Couverture ajustée | Largeur D03 | Largeur ajustée | Winkler D03 | Winkler ajusté |")
            print("|---|" + "---:|" * 11)
            for name, result in group.items():
                m = result[cohort]
                scores = [m[method][key] for key in ("coverage", "width", "winkler")
                          for method in ("baseline", "adaptive")]
                values = [m["issued"], m["labels"], m["paired"], m["mae"], m["bias"], *scores]
                print("|", " | ".join([name, *map(fmt, values)]), "|")
        print()
        for name, result in group.items():
            status = ", ".join(result["rejections"]) or "admissible"
            missing = result["missing_hours_by_day"]
            print(f"* {name}, {len(missing)} jours incomplets, {sum(missing.values())} heures "
                  f"sans cible, seuil des pointes {fmt(result['peak_threshold_mwh'])} MWh, {status}.")
        print()


def audit(history, new, manifest, output):
    panel, provenance = inputs(history, new, manifest)
    report = json.loads((output / "scores26.json").read_text())
    path = output / "predictions26.csv.gz"
    expected = {"schema": "gazflow-forecast-evaluation/2026-blind-v1", "sources": provenance,
                "predictions_sha256": sha256(path.read_bytes()).hexdigest(),
                "results": {}, "gates_pass": True}
    with gzip.open(path, "rt", encoding="utf-8", newline="") as stream:
        reader = csv.DictReader(stream)
        if reader.fieldnames != FIELDS:
            raise ValueError("Colonnes inattendues")
        for scenario in ("main", "sensitivity"):
            group = expected["results"][scenario] = {}
            for series, method in METHOD.items():
                sample = []
                base = panel[series]
                for record in reference(base, method, scenario):
                    row = next(reader, None)
                    if row is None or None in row:
                        raise ValueError("Grille horaire incomplète ou colonne en trop")
                    check_row(row, {**record, "method": method, "series": series, "scenario": scenario})
                    sample.append(record)
                if len(sample) != 7296:
                    raise ValueError("Nombre de prévisions incompatible")
                selected = sorted(y for start, end, y in base if start.astimezone(ZONE).year == 2024
                                  and (start + 2 * HOUR if scenario == "main" else end + DAY)
                                  <= midnight(SEED))
                threshold = selected[(95 * len(selected) - 1) // 100]
                cell = group[series] = decision(sample, threshold)
                expected["gates_pass"] &= cell["pass"]
                print(scenario, series, file=sys.stderr, flush=True)
        if next(reader, None) is not None:
            raise ValueError("Prévisions supplémentaires")
    compare(expected, report)
    tables(expected["results"])
    print("72 960 prévisions vérifiées. Décision globale", "admissible" if expected["gates_pass"] else "refus")
    return 0 if expected["gates_pass"] else 1


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("history", "new", "manifest", "output"):
        parser.add_argument(key, type=Path)
    try:
        sys.exit(audit(**vars(parser.parse_args())))
    except (ValueError, KeyError, TypeError, OSError, IndexError, EOFError, csv.Error) as err:
        print(f"Preuve invalide ({err})", file=sys.stderr)
        sys.exit(2)
