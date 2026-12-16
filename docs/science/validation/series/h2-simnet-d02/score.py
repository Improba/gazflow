"""Score sealed predictions against evaluator-only D01 targets, without refitting."""

import argparse
import csv
from hashlib import sha256
import json
import math
from pathlib import Path
from statistics import mean

TARGETS = ("PS2", "MFS4")
START, END = 5000, 20_000
STATUSES = ("in_range", "extrapolation")
FIELDS = ("utc_ms", "estimate", "lower", "upper", "persistence", "status")


def summarize(rows):
    if not rows:
        return {"samples": 0}
    absolute = sorted(abs(error) for error, _, _ in rows)
    return {"samples": len(rows), "bias": mean(error for error, _, _ in rows),
            "mae": mean(absolute), "rmse": math.sqrt(mean(error * error for error, _, _ in rows)),
            "p95_absolute": absolute[math.ceil(0.95 * len(rows)) - 1],
            "coverage": mean(covered for _, covered, _ in rows),
            "persistence_mae": mean(error for _, _, error in rows)}


def score(predictions, withheld, seals):
    seal = json.loads(seals.read_bytes())
    payloads = {sensor: (predictions / f"{sensor}.csv").read_bytes() for sensor in TARGETS}
    for sensor, payload in payloads.items():
        if sha256(payload).hexdigest() != seal["predictions"][f"{sensor}.csv"]:
            raise ValueError(f"Prediction hash mismatch for {sensor}")
    truth = json.loads(withheld.read_bytes())
    if [row["t_s"] for row in truth] != list(range(START, END)):
        raise ValueError("Invalid withheld truth grid")
    report = {}
    for sensor, payload in payloads.items():
        by_status = {status: [] for status in STATUSES}
        reader = csv.DictReader(payload.decode("utf-8").splitlines())
        if tuple(reader.fieldnames) != FIELDS:
            raise ValueError(f"Invalid prediction columns for {sensor}")
        persisted = None
        for row, actual in zip(reader, truth, strict=True):
            estimate, low, high, baseline = (float(row[key]) for key in FIELDS[1:5])
            target = actual[sensor]
            if (int(row["utc_ms"]) != 1000 * actual["t_s"] or row["status"] not in by_status
                    or not all(math.isfinite(x) for x in (target, estimate, low, high, baseline))
                    or not low <= estimate <= high or (persisted is not None and persisted != baseline)):
                raise ValueError(f"Invalid prediction for {sensor} at {actual['t_s']}")
            persisted = baseline
            by_status[row["status"]].append((estimate - target, low <= target <= high, abs(baseline - target)))
        overall = summarize(by_status["in_range"] + by_status["extrapolation"])
        wins = overall["mae"] < overall["persistence_mae"]
        covers = overall["coverage"] >= 0.90
        report[sensor] = {"all": overall, "extrapolation_rate": len(by_status["extrapolation"]) / len(truth),
                          "by_status": {status: summarize(rows) for status, rows in by_status.items()},
                          "mae_below_persistence": wins, "coverage_at_least_90_percent": covers,
                          "verdict": "pass" if wins and covers else "fail"}
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("predictions", "withheld", "seals"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    print(json.dumps(score(args.predictions, args.withheld, args.seals), indent=2, allow_nan=False))
