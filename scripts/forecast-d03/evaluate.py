#!/usr/bin/env python3
"""Read frozen ODRÉ exports and produce a leakage-audited offline evaluation."""
import argparse
import csv
from collections import Counter
from datetime import UTC, date, datetime, time, timedelta
from gzip import GzipFile
from hashlib import sha256
from io import TextIOWrapper
import json
from math import ceil, isclose, isfinite
from pathlib import Path
from statistics import mean
from zoneinfo import ZoneInfo

from forecast import HOUR, METHODS, Observation, Settings, walk_forward

ROOT = Path(__file__).resolve().parents[2]
SPEC = ROOT / "docs/testing/forecast-d03"
SCENARIOS = ("main", "sensitivity")


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def utc_values(local, zone):
    candidates = set()
    for fold in (0, 1):
        instant = local.replace(tzinfo=zone, fold=fold).astimezone(UTC)
        if instant.astimezone(zone).replace(tzinfo=None) == local:
            candidates.add(instant)
    return candidates


def row_slots(day, start_hour, zone):
    base = datetime.combine(day, time(start_hour))
    starts = [utc_values(base + i * HOUR, zone) for i in range(25)]
    if any(len(choices) != 1 for choices in starts):
        return None
    hours = [next(iter(choices)) for choices in starts]
    if any(end - start != HOUR for start, end in zip(hours, hours[1:])):
        return None
    return hours[:-1], hours[-1]


def hourly_columns(headers):
    result = {}
    for hour in range(24):
        alternatives = {f"{hour:02}_00", f"{hour:02}_00_00"} & set(headers)
        if len(alternatives) != 1:
            raise ValueError(f"colonne horaire {hour:02} manquante ou dupliquée")
        result[hour] = next(iter(alternatives))
    return result


def numeric(raw):
    value = float(raw)
    if not isfinite(value) or value < 0:
        raise ValueError("consommation non finie ou négative")
    return value


def load_source(path, spec, zone, plan):
    dataset = {}
    start = date.fromisoformat(plan["data_start"])
    until = date.fromisoformat(plan["holdout"][1])
    counts = Counter()
    with path.open(encoding="utf-8-sig", newline="") as stream:
        rows = csv.DictReader(stream, delimiter=";")
        columns = hourly_columns(rows.fieldnames or [])
        regional = "code_region" in (rows.fieldnames or [])
        for row in rows:
            counts["input_rows"] += 1
            if row["statut"] != "Définitif":
                counts["excluded_nondefinitive"] += 1
                continue
            day = date.fromisoformat(row["date"])
            if not start <= day < until:
                raise ValueError("date hors extraction figée")
            operator = (row["operateur"], row["code_region"]) if regional else row["operateur"]
            key = day, operator
            if key in dataset:
                raise ValueError(f"ligne définitive en double : {key}")
            if row.get("date_heure"):
                timestamp = datetime.fromisoformat(row["date_heure"])
                local = timestamp.astimezone(zone)
                if timestamp.utcoffset() is None or local.date() != day or local.hour != spec["row_start_hour"] or local.minute or local.second:
                    raise ValueError(f"ancre publiée incompatible : {key}")
            if any(not row[name] for name in columns.values()):
                counts["excluded_missing_hours"] += 1
                dataset[key] = None
                continue
            values = [numeric(row[columns[(spec["row_start_hour"] + offset) % 24]]) for offset in range(24)]
            total = numeric(row["conso_journaliere_mwh_pcs_0degc"])
            if not isclose(sum(values), total, rel_tol=0.005, abs_tol=1.0):
                raise ValueError(f"somme des heures incompatible avec le total de {key}")
            dataset[key] = values
            counts["checked_totals"] += 1
    panel = {}
    for name, members in spec["targets"].items():
        keys = [tuple(member) if isinstance(member, list) else member for member in members]
        audit = Counter()
        base = []
        for offset in range((until - start).days):
            day = start + timedelta(days=offset)
            slots = row_slots(day, spec["row_start_hour"], zone)
            if slots is None:
                audit["excluded_civil_transition_rows"] += 1
                continue
            parts = [dataset.get((day, component)) for component in keys]
            if any(part is None for part in parts):
                audit["excluded_incomplete_rows"] += 1
                continue
            hours, row_end = slots
            base.extend((instant, row_end, sum(values)) for instant, values in zip(hours, zip(*parts), strict=True))
            audit["included_rows"] += 1
        panel[name] = (base, dict(audit))
    return panel, dict(counts)


def observations(base, scenario):
    result = []
    for start, row_end, value in base:
        received = start + 2 * HOUR if scenario == "main" else row_end + timedelta(days=1)
        result.append(Observation(start, received, value))
    return result


def origins(start, until, zone):
    cursor = datetime.combine(start, time(), zone).astimezone(UTC)
    end = datetime.combine(until, time(), zone).astimezone(UTC)
    while cursor < end:
        yield cursor
        cursor += HOUR


def result_metrics(rows):
    if not rows:
        return {"n": 0, "bias": None, "mae": None, "interval_n": 0, "coverage": None, "width": None}
    errors = [prediction.estimate.value - actual for prediction, actual in rows]
    intervals = [(prediction, actual) for prediction, actual in rows if prediction.low is not None]
    return {
        "n": len(errors),
        "bias": mean(errors),
        "mae": mean(map(abs, errors)),
        "interval_n": len(intervals),
        "coverage": mean(prediction.low <= actual <= prediction.high for prediction, actual in intervals) if intervals else None,
        "width": mean(prediction.high - prediction.low for prediction, _actual in intervals) if intervals else None,
    }


def evaluate_series(series, base, plan, zone, scenario, writer):
    obs = observations(base, scenario)
    actual = {row.start: row for row in obs}
    data_start = date.fromisoformat(plan["data_start"])
    selection, split = map(date.fromisoformat, plan["selection"])
    holdout, end = map(date.fromisoformat, plan["holdout"])
    if split != holdout or not data_start < selection < holdout < end:
        raise ValueError("fenêtres d’évaluation chronologiques et contiguës requises")
    settings = Settings(
        **{key: plan["calendar_residual"][key] for key in ("history_days", "minimum_same_hour_samples", "recent_hour_samples", "minimum_residual_samples")},
        **{key: plan["intervals"][key] for key in ("coverage_target", "residual_window_days", "minimum_completed_evaluations")},
    )
    if plan["forecast_horizon_hours"] != 1 or tuple(plan["methods"]) != METHODS:
        raise ValueError("résolution horaire et méthodes figées requises")
    cutoff = next(origins(holdout, end, zone))
    values = sorted(row.value for stamp, row in actual.items()
                    if selection <= stamp.astimezone(zone).date() < holdout and row.received <= cutoff)
    threshold = values[ceil(0.95 * len(values)) - 1] if values else None
    atypical = {date.fromisoformat(label) for label in plan["atypical_holdout_days"]}

    cohorts = ("selection", "holdout", "holdout_peaks", "holdout_atypical")
    all_methods = {name: {method: [] for method in METHODS} for name in cohorts}
    paired = {name: {method: [] for method in METHODS} for name in cohorts}
    counts = {name: Counter() for name in cohorts}
    for period in walk_forward(obs, origins(data_start, end, zone), zone, settings):
        issue = period[METHODS[0]].issue
        day = issue.astimezone(zone).date()
        if day < selection:
            continue
        row = actual.get(issue)
        group = "selection" if day < holdout else "holdout"
        observed = row.value if row is not None and (group == "holdout" or row.received <= cutoff) else None
        labels = [group]
        if group == "holdout" and day in atypical:
            labels.append("holdout_atypical")
        if group == "holdout" and threshold is not None and observed is not None and observed >= threshold:
            labels.append("holdout_peaks")
        for label in labels:
            counts[label]["issued"] += 1
        complete_case = observed is not None and all(item.estimate is not None for item in period.values())
        for label in labels:
            counts[label]["labeled"] += observed is not None
            counts[label]["paired"] += complete_case
        for method, prediction in period.items():
            estimate = prediction.estimate
            if estimate is not None and estimate.latest_input > issue:
                raise RuntimeError("entrée future utilisée")
            if prediction.last_calibration_receipt is not None and prediction.last_calibration_receipt > issue:
                raise RuntimeError("résidu futur utilisé")
            if observed is not None and estimate is not None:
                for label in labels:
                    all_methods[label][method].append((prediction, observed))
                    if complete_case:
                        paired[label][method].append((prediction, observed))
            writer.writerow(
                (scenario, series, group, issue.isoformat(), (issue + HOUR).isoformat(),
                 day.isoformat(), method, observed, estimate.value if estimate else None,
                 estimate.latest_input.isoformat() if estimate else None, prediction.low, prediction.high,
                 prediction.last_calibration_receipt.isoformat() if prediction.last_calibration_receipt else None)
            )

    metrics = {}
    for group in cohorts:
        metrics[group] = {
            "counts": {key: counts[group][key] for key in ("issued", "labeled", "paired")},
            "paired": {method: result_metrics(rows) for method, rows in paired[group].items()},
            "by_method": {method: result_metrics(rows) for method, rows in all_methods[group].items()},
        }
    selection_scores = metrics["selection"]["paired"]
    chosen = min(METHODS, key=lambda method: selection_scores[method]["mae"]) if counts["selection"]["paired"] else None
    best_reference = min(METHODS[:3], key=lambda method: selection_scores[method]["mae"]) if chosen else None
    return {"peak_threshold_mwh": threshold, "selection_choice": chosen, "selection_best_reference": best_reference, "metrics": metrics}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path, help="répertoire des trois exports CSV figés")
    parser.add_argument("output", type=Path, help="nouveau répertoire pour les preuves")
    args = parser.parse_args()
    plan_path = SPEC / "evaluation-plan.json"
    plan = json.loads(plan_path.read_text())
    source_path = SPEC / "sources.json"
    sources = json.loads(source_path.read_text())
    zone = ZoneInfo(plan["calendar_zone"])
    all_series = {}
    audit = {}
    for spec in sources["files"]:
        path = args.data / spec["file"]
        if digest(path) != spec["sha256"]:
            raise ValueError(f"empreinte non conforme : {path.name}")
        panel, statistics = load_source(path, spec, zone, plan)
        all_series.update(panel)
        audit[path.name] = statistics
    if tuple(all_series) != tuple(plan["series"]):
        raise ValueError("liste des séries différente du plan gelé")

    args.output.mkdir()
    results = {
        "plan_sha256": digest(plan_path), "sources_manifest_sha256": digest(source_path),
        "input_sha256": {spec["file"]: spec["sha256"] for spec in sources["files"]},
        "source_audit": audit, "series_audit": {name: statistics for name, (_base, statistics) in all_series.items()},
        "scenarios": {},
    }
    destination = args.output / "predictions.csv.gz"
    with destination.open("wb") as stream, GzipFile(fileobj=stream, filename="", mode="wb", mtime=0, compresslevel=4) as archive:
        with TextIOWrapper(archive, encoding="utf-8", newline="") as csv_stream:
            writer = csv.writer(csv_stream, lineterminator="\n")
            writer.writerow(["scenario", "series", "window", "issued_at_utc", "target_end_utc", "local_date", "method",
                             "actual_mwh", "prediction_mwh", "last_input_receipt_utc", "low_mwh", "high_mwh", "last_calibration_receipt_utc"])
            for scenario in SCENARIOS:
                results["scenarios"][scenario] = {}
                for name, (base, _statistics) in all_series.items():
                    results["scenarios"][scenario][name] = evaluate_series(name, base, plan, zone, scenario, writer)
                    print(f"{scenario} · {name}", flush=True)
    results["predictions_sha256"] = digest(destination)
    (args.output / "scores.json").write_text(json.dumps(results, ensure_ascii=False, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
