#!/usr/bin/env python3
"""Check reception bounds and independently reconstruct all paired metrics."""
import argparse
from collections import defaultdict
import csv
from datetime import datetime, timedelta
import gzip
from hashlib import sha256
from itertools import groupby
import json
from math import ceil, isclose, isfinite
from pathlib import Path
from zoneinfo import ZoneInfo

from forecast import METHODS


def key(row):
    return row["scenario"], row["series"], row["window"], row["issued_at_utc"]


def check(directory, plan_path):
    plan = json.loads(plan_path.read_text())
    scores = json.loads((directory / "scores.json").read_text())
    assert sha256(plan_path.read_bytes()).hexdigest() == scores["plan_sha256"]
    artifact = directory / "predictions.csv.gz"
    assert sha256(artifact.read_bytes()).hexdigest() == scores["predictions_sha256"]
    atypical = set(plan["atypical_holdout_days"])
    zone = ZoneInfo(plan["calendar_zone"])
    groups = defaultdict(lambda: [0, 0.0, 0.0, 0, 0, 0.0])
    selection_labels = defaultdict(list)
    rows = 0
    inputs = 0
    residuals = 0
    with gzip.open(artifact, "rt", encoding="utf-8", newline="") as stream:
        for (scenario, series, window, origin), batch in groupby(csv.DictReader(stream), key):
            records = list(batch)
            assert tuple(row["method"] for row in records) == METHODS
            issue = datetime.fromisoformat(origin)
            day = records[0]["local_date"]
            assert day == issue.astimezone(zone).date().isoformat()
            assert plan[window][0] <= day < plan[window][1]
            target = issue + timedelta(hours=1)
            assert all(datetime.fromisoformat(row["target_end_utc"]) == target for row in records)
            assert len({row["actual_mwh"] for row in records}) == 1
            for row in records:
                rows += 1
                if row["prediction_mwh"]:
                    assert isfinite(float(row["prediction_mwh"])) and float(row["prediction_mwh"]) >= 0
                    assert datetime.fromisoformat(row["last_input_receipt_utc"]) <= issue
                    inputs += 1
                else:
                    assert not row["last_input_receipt_utc"] and not row["last_calibration_receipt_utc"]
                if row["last_calibration_receipt_utc"]:
                    assert datetime.fromisoformat(row["last_calibration_receipt_utc"]) <= issue
                    assert 0 <= float(row["low_mwh"]) <= float(row["high_mwh"])
                    residuals += 1
            if not records[0]["actual_mwh"]:
                continue
            actual = float(records[0]["actual_mwh"])
            if window == "selection":
                selection_labels[scenario, series].append(actual)
            paired = all(row["prediction_mwh"] for row in records)
            cohorts = [window]
            threshold = scores["scenarios"][scenario][series]["peak_threshold_mwh"]
            if window == "holdout" and day in atypical:
                cohorts.append("holdout_atypical")
            if window == "holdout" and threshold is not None and actual >= threshold:
                cohorts.append("holdout_peaks")
            for row in records:
                if not row["prediction_mwh"]:
                    continue
                groups_to_count = ("by_method", "paired") if paired else ("by_method",)
                for cohort in cohorts:
                    for comparison in groups_to_count:
                        total = groups[scenario, series, cohort, comparison, row["method"]]
                        error = float(row["prediction_mwh"]) - actual
                        total[0] += 1
                        total[1] += error
                        total[2] += abs(error)
                        if row["low_mwh"]:
                            low, high = map(float, (row["low_mwh"], row["high_mwh"]))
                            total[3] += 1
                            total[4] += low <= actual <= high
                            total[5] += high - low
    tables = 0
    for scenario, collection in scores["scenarios"].items():
        for series, summary in collection.items():
            selection = sorted(selection_labels[scenario, series])
            assert summary["peak_threshold_mwh"] == (selection[ceil(0.95 * len(selection)) - 1] if selection else None)
            for cohort, metrics in summary["metrics"].items():
                for comparison in ("paired", "by_method"):
                    for method, advertised in metrics[comparison].items():
                        n, bias, absolute, interval_n, covered, width = groups[scenario, series, cohort, comparison, method]
                        assert n == advertised["n"] and interval_n == advertised["interval_n"]
                        for key_name, numerator, denominator in (
                            ("bias", bias, n), ("mae", absolute, n), ("coverage", covered, interval_n), ("width", width, interval_n)
                        ):
                            if denominator:
                                assert isclose(advertised[key_name], numerator / denominator, rel_tol=1e-10, abs_tol=1e-8)
                            else:
                                assert advertised[key_name] is None
                        tables += 1
    return {"rows": rows, "causal_point_estimates": inputs,
            "causal_intervals": residuals, "metric_cells_verified": tables}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("proof", type=Path)
    parser.add_argument("plan", type=Path)
    args = parser.parse_args()
    print(json.dumps(check(args.proof, args.plan), indent=2))
