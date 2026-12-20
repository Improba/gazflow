"""Diagnostic rétrospectif sur les séries D03-26 déjà examinées."""
import argparse
import csv
from datetime import date
import gzip
import json
from pathlib import Path
from statistics import mean

from evaluate import SPEC, digest, observations, origins
from evaluate26 import SETTINGS, interval_score
from protocol26 import METHOD, OLD, PLAN, START, STOP, ZONE, inputs, peak
from variation import walk_forward


ARCHIVE = "9c8000d2a4b8cba5021d41ec21172f3dbda43533f7e5a4dffb33435f59ddedfe"


def summary(points):
    if not points:
        return None
    return {
        "mae_mwh": mean(abs(y - p) for y, p, _, _ in points),
        "bias_mwh": mean(p - y for y, p, _, _ in points),
        "coverage": mean(lo <= y <= hi for y, _, lo, hi in points),
        "width_mwh": mean(hi - lo for _, _, lo, hi in points),
        "winkler_mwh": mean(interval_score(y, lo, hi) for y, _, lo, hi in points),
    }


def compare(obs, reference):
    threshold = peak(obs)
    labels = {row.start: row for row in obs}
    times = origins(date.fromisoformat(OLD["data_start"]), STOP, ZONE)
    issued = (p for p in walk_forward(obs, times, ZONE, SETTINGS)
              if p.issue.astimezone(ZONE).date() >= START)
    methods = {"baseline": [], "variation": []}
    n = 0
    for p, r in zip(issued, reference, strict=True):
        n += 1
        if p.issue.isoformat() != r["issue_utc"] or p.issue != p.target:
            raise ValueError("Grilles désalignées")
        row = labels.get(p.issue)
        if row is None:
            if r["actual"] or r["received_utc"]:
                raise ValueError("Cible inattendue")
            continue
        if row.value != float(r["actual"]) or row.received.isoformat() != r["received_utc"]:
            raise ValueError("Cible ou réception modifiée")
        if p.estimate is None or p.low is None or p.high is None or p.last_calibration_receipt is None:
            raise ValueError("Prévision manquante pour une cible mesurée")
        if max(p.last_calibration_receipt, p.estimate.latest_input) > p.issue:
            raise ValueError("Fuite temporelle")
        methods["baseline"].append((row.value, float(r["point"]), float(r["baseline_low"]),
                                    float(r["baseline_high"])))
        methods["variation"].append((row.value, p.estimate.value, p.low, p.high))
    if n != PLAN["hours"]:
        raise ValueError("Grille incomplète")
    groups = {"grid": n, "threshold_mwh": threshold}
    for key, only_peaks in (("all", False), ("peaks", True)):
        groups[key] = {}
        for name, points in methods.items():
            paired = [r for r in points if not only_peaks or r[0] >= threshold]
            groups[key]["pairs"] = len(paired)
            groups[key][name] = summary(paired)
    return groups


def run(history, new, archive):
    if digest(archive) != ARCHIVE:
        raise ValueError("Prévisions D03-26 différentes du relevé contrôlé")
    panel, _ = inputs(history, new, SPEC / "new26.sha256")
    records = {(s, k): [] for s in PLAN["scenarios"] for k in METHOD}
    with gzip.open(archive, "rt", encoding="utf-8", newline="") as stream:
        for record in csv.DictReader(stream):
            series = record["series"]
            if record["method"] != METHOD[series]:
                raise ValueError("Méthode différente du plan")
            records[record["scenario"], series].append(record)
    return {scenario: {series: compare(observations(panel[series], scenario),
                                       records[scenario, series]) for series in METHOD}
            for scenario in PLAN["scenarios"]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("history", "new", "archive"):
        parser.add_argument(name, type=Path)
    print(json.dumps(run(**vars(parser.parse_args())), indent=2, allow_nan=False))
