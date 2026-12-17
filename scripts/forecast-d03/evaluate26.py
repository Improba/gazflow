"""Blind D03-26. Causal adaptive intervals on the unchanged D03 point forecasts."""
import argparse
from bisect import bisect_left, insort
from collections import Counter
import csv
from datetime import date, timedelta
from gzip import GzipFile
from heapq import heappop, heappush
from io import TextIOWrapper
import json
from math import ceil
from pathlib import Path
from statistics import mean

from evaluate import digest, observations, origins
from forecast import Settings, walk_forward
from protocol26 import METHOD, OLD, PLAN, SEED, START, STOP, ZONE, inputs, peak

PARAM = PLAN["adjustment"]
SETTINGS = Settings(**{k: OLD["calendar_residual"][k] for k in (
    "history_days", "minimum_same_hour_samples", "recent_hour_samples", "minimum_residual_samples")},
    **{k: OLD["intervals"][k] for k in ("coverage_target", "residual_window_days",
                                       "minimum_completed_evaluations")})
COLUMNS = ("scenario", "series", "method", "issue_utc", "local_date", "actual", "received_utc",
           "point", "input_utc", "baseline_low", "baseline_high", "baseline_receipt_utc",
           "adaptive_low", "adaptive_high", "adaptive_receipt_utc", "scale_mwh",
           "level_bp", "normalized_count", "updates")


def block(stamp):
    return stamp.astimezone(ZONE).hour // PARAM["block_hours_local"]


class Rolling:
    def __init__(self, days):
        self.window = timedelta(days=days)
        self.items, self.targets = [], []

    def add(self, stamp, item):
        heappush(self.targets, (stamp, item))
        insort(self.items, item)

    def at(self, issue):
        while self.targets and self.targets[0][0] < issue - self.window:
            _, item = heappop(self.targets)
            self.items.pop(bisect_left(self.items, item))
        return self.items


def upper_quartile(items, fallback=None):
    if len(items) < PARAM["minimum"]:
        return fallback
    return items[ceil(.75 * len(items)) - 1]


class Adaptive:
    """Save each scale at issue, never recompute it after the corresponding label arrives."""
    def __init__(self):
        self.absolute = Rolling(PARAM["window_days"])
        self.standardized = Rolling(PARAM["window_days"])
        self.recent = Rolling(PARAM["recent_days"])
        self.blocks = [Rolling(PARAM["window_days"]) for _ in range(24 // PARAM["block_hours_local"])]
        self.pending = {}
        self.level = PARAM["level_initial_bp"]
        self.latest = None
        self.updates = 0

    def receive(self, row, issue):
        if row.received > issue:
            raise ValueError("Résidu futur")
        if (saved := self.pending.pop(row.start, None)) is None:
            return
        point, scale, low, high = saved
        error = abs(point - row.value)
        self.absolute.add(row.start, error)
        self.recent.add(row.start, error)
        self.blocks[block(row.start)].add(row.start, error)
        self.latest = row.received
        if scale is not None:
            self.standardized.add(row.start, error / scale)
        if low is not None:
            delta = PARAM["hit_bp" if low <= row.value <= high else "miss_bp"]
            lower, upper = PARAM["level_limits_bp"]
            self.level = min(upper, max(lower, self.level + delta))
            self.updates += 1

    def predict(self, issue, point):
        reference = upper_quartile(self.absolute.at(issue))
        errors = self.standardized.at(issue)
        scale = low = high = None
        if reference is not None:
            samples = (reference, upper_quartile(self.recent.at(issue), reference),
                       upper_quartile(self.blocks[block(issue)].at(issue), reference))
            scale = max(PARAM["scale_floor_mwh"], sum(x * w for x, w in zip(
                samples, PARAM["q75_weights_global_recent_block"], strict=True)))
        if point is not None:
            if scale is not None and len(errors) >= PARAM["minimum"]:
                rank = (self.level * (len(errors) + 1) + 9999) // 10000
                radius = scale * errors[rank - 1]
                low, high = max(0., point - radius), point + radius
            self.pending[issue] = point, scale, low, high
        return low, high, self.latest, scale, self.level, len(errors), self.updates


def forecasts(obs, method, schedule, seed=SEED):
    arrivals = sorted(obs, key=lambda row: (row.received, row.start))
    engine, index = Adaptive(), 0
    for period in walk_forward(arrivals, schedule, ZONE, SETTINGS):
        pred = period[method]
        when = pred.issue
        if when.astimezone(ZONE).date() < seed:
            continue
        while index < len(arrivals) and arrivals[index].received <= when:
            engine.receive(arrivals[index], when)
            index += 1
        point = pred.estimate.value if pred.estimate else None
        update = engine.predict(when, point)
        latest = pred.estimate.latest_input if pred.estimate else None
        if any(t is not None and t > when for t in (latest, pred.last_calibration_receipt, update[2])):
            raise RuntimeError("Réception postérieure à la prévision")
        yield (when, point, latest, pred.low, pred.high, pred.last_calibration_receipt, *update)


def iso(value):
    return value.isoformat() if hasattr(value, "isoformat") else value


def grid(obs, method, series, scenario):
    actuals = {row.start: row for row in obs}
    schedule = origins(date.fromisoformat(OLD["data_start"]), STOP, ZONE)
    for when, *prediction in forecasts(obs, method, schedule):
        day = when.astimezone(ZONE).date()
        if day < START:
            continue
        label = actuals.get(when)
        yield dict(zip(COLUMNS, map(iso, (scenario, series, method, when, day,
                   label.value if label else None, label.received if label else None, *prediction)),
                   strict=True))


def interval_score(y, low, high):
    return high - low + 20 * max(low - y, y - high, 0.)


def metrics(rows):
    valid = [r for r in rows if r["actual"] is not None]
    points = [r for r in valid if r["point"] is not None]
    errors = [r["point"] - r["actual"] for r in points]
    paired = [r for r in points if r["baseline_low"] is not None and r["adaptive_low"] is not None]
    out = {"issued": len(rows), "labels": len(valid), "points": len(points),
           "mae": mean(map(abs, errors)) if errors else None, "bias": mean(errors) if errors else None,
           "paired": len(paired)}
    for kind in ("baseline", "adaptive"):
        triples = [(r["actual"], r[kind + "_low"], r[kind + "_high"]) for r in paired]
        out[kind] = {"issued": sum(r[kind + "_low"] is not None for r in rows),
                     "coverage": mean(l <= y <= h for y, l, h in triples) if triples else None,
                     "width": mean(h - l for _, l, h in triples) if triples else None,
                     "winkler": mean(interval_score(*t) for t in triples) if triples else None}
    return out


def objections(all_hours, peaks):
    g = PLAN["gates_each_series_each_scenario"]
    issues = []
    if all_hours["paired"] < PLAN["hours"] * g["minimum_paired_share_grid"]:
        issues.append("support")
    if all_hours["paired"] != all_hours["labels"]:
        issues.append("unpaired")
    if all_hours["paired"]:
        base, adjusted = all_hours["baseline"], all_hours["adaptive"]
        lo, hi = g["coverage_range"]
        if not lo <= adjusted["coverage"] <= hi:
            issues.append("coverage")
        if abs(adjusted["coverage"] - .9) > abs(base["coverage"] - .9) + g["maximum_increase_target_distance"]:
            issues.append("target_distance")
        if adjusted["width"] > base["width"] * g["maximum_width_ratio"]:
            issues.append("width")
        if (adjusted["winkler"] >= base["winkler"] or
                adjusted["winkler"] > base["winkler"] * g["maximum_winkler_ratio"]):
            issues.append("winkler")
    if peaks["paired"] < g["minimum_peak_pairs"]:
        issues.append("peak_support")
    if peaks["paired"]:
        if peaks["adaptive"]["coverage"] < g["minimum_peak_coverage"]:
            issues.append("peak_coverage")
        if peaks["adaptive"]["winkler"] > peaks["baseline"]["winkler"] * g["maximum_peak_winkler_ratio"]:
            issues.append("peak_winkler")
    return issues


def summarize(rows, threshold):
    expected = Counter(r["local_date"] for r in rows)
    labels = Counter(r["local_date"] for r in rows if r["actual"] is not None)
    incomplete = {day: total - labels[day] for day, total in expected.items() if total > labels[day]}
    all_hours = metrics(rows)
    peaks = metrics([r for r in rows if r["actual"] is not None and r["actual"] >= threshold])
    reasons = objections(all_hours, peaks)
    return {"peak_threshold_mwh": threshold, "all": all_hours, "peaks": peaks,
            "incomplete_days": metrics([r for r in rows if r["local_date"] in incomplete]),
            "missing_hours_by_day": incomplete, "rejections": reasons, "pass": not reasons}


def run(history, new, manifest, output):
    panel, provenance = inputs(history, new, manifest)
    output.mkdir()
    report = {"schema": PLAN["schema"], "sources": provenance, "results": {}}
    destination = output / "predictions26.csv.gz"
    with destination.open("xb") as file, GzipFile(fileobj=file, filename="", mode="wb",
                                                   mtime=0, compresslevel=4) as archive:
        with TextIOWrapper(archive, encoding="utf-8", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=COLUMNS, lineterminator="\n")
            writer.writeheader()
            for scenario in PLAN["scenarios"]:
                report["results"][scenario] = {}
                for name, method in METHOD.items():
                    obs = observations(panel[name], scenario)
                    rows = list(grid(obs, method, name, scenario))
                    if len(rows) != PLAN["hours"]:
                        raise ValueError("Grille horaire incomplète")
                    writer.writerows(rows)
                    result = summarize(rows, peak(obs))
                    report["results"][scenario][name] = result
                    print(scenario, name, result["rejections"] or "admissible", flush=True)
    report["predictions_sha256"] = digest(destination)
    report["gates_pass"] = all(cell["pass"] for group in report["results"].values()
                               for cell in group.values())
    (output / "scores26.json").write_text(json.dumps(report, ensure_ascii=False, indent=2,
                                                      allow_nan=False) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("history", "new", "manifest", "output"):
        parser.add_argument(key, type=Path)
    run(**vars(parser.parse_args()))
