"""Score the predictions with the separately revealed truth and audit the balance."""

import argparse
import json
from pathlib import Path
from statistics import mean, median

from predict import quantile
from prepare import DEV, FIT, N, verify_run, write


def score(predictions, truth, width=None):
    signed = [estimate - actual for estimate, actual in zip(predictions, truth, strict=True)]
    if not signed:
        return None
    errors = list(map(abs, signed))
    result = {
        "count": len(errors),
        "mae": mean(errors),
        "bias": mean(signed),
        "p95": quantile(errors, 0.95),
        "max": max(errors),
    }
    if width is not None:
        result["covered"] = sum(v <= width for v in errors)
        result["coverage"] = result["covered"] / len(errors)
        result["width"] = width * 2
    return result


def balance_score(values):
    absolute = list(map(abs, values))
    return {
        "count": len(absolute),
        "median": median(absolute),
        "p95": quantile(absolute, 0.95),
        "max": max(absolute),
        "abs_le_0_01": sum(v <= 0.01 for v in absolute) / len(absolute),
    }


def evaluate(predictions, truth, balance):
    if len(truth) != N - DEV or len(balance) != N or predictions["first_rank"] != DEV + 1:
        raise ValueError("Grille réservée incorrecte")
    peak = [i for i, v in enumerate(truth) if abs(v) >= predictions["peak_abs_flow"]]
    peak_truth = [truth[i] for i in peak]
    persistence = {
        "all": score([predictions["persistence"]] * len(truth), truth),
        "peak": score([predictions["persistence"]] * len(peak), peak_truth),
    }
    report = {
        "persistence": persistence,
        "peak_abs_flow": predictions["peak_abs_flow"],
        "models": {},
        "near_identity_of_source_balance": {
            "fit": balance_score(balance[:FIT]),
            "calibration": balance_score(balance[FIT:DEV]),
            "masked": balance_score(balance[DEV:]),
        },
    }
    for name, model in predictions["models"].items():
        values, outside = zip(*model["predictions"], strict=True)
        overall = score(values, truth, model["half_width"])
        at_peak = score([values[i] for i in peak], peak_truth, model["half_width"])
        gates = {
            "improves_mae": overall["mae"] < persistence["all"]["mae"],
            "coverage_at_least_90_pct": overall["coverage"] >= 0.9,
            "peak_mae_not_worsened": at_peak["mae"] <= persistence["peak"]["mae"] if peak else None,
        }
        report["models"][name] = {
            "all": overall,
            "peak": at_peak,
            "outside_count": sum(outside),
            "criteria": gates,
            "all_criteria_met": all(gates.values()),
        }
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()

    def load(filename):
        return json.loads((args.folder / filename).read_text())

    verify_run(args.folder, load("predictions.sha256.json"))
    report = evaluate(load("predictions.json"), load("truth.json"), load("balance-raw.json"))
    write(args.folder / "results.json", report)


if __name__ == "__main__":
    main()
