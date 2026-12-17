"""Reuse the B14 independent checks. A partial interval is never a full result."""
import argparse
import json
from math import isclose, isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "b14"))
from check_manoeuvres import active, balances, check, regulator

CASES = {"active_dx125_dt4": (125, 4, 180), "c1_adaptive_dx500": (500, 60, 14400),
         "c1_adaptive_dx200": (200, 60, 14400)}
ESTIMATORS = ("step_doubling", "embedded")


def assess(run):
    name = run["name"]
    cell, step, horizon = CASES[name]
    rows = run["observations"]
    summary = run["summary"]
    times = [r["t"] for r in rows]
    check(run["adaptive"] is True and run["cell_m"] == cell and run["max_step_s"] == step
          and run["length_m"] == 10000 and all(isfinite(t) and t <= horizon for t in times)
          and all(0 < t - s <= step + 1e-8 for s, t in zip([0] + times, times)), "Unexpected study")
    until = times[-1] if rows else 0
    report = dict(status=summary["status"], accepted=len(rows), until_s=until,
                  balances=balances(run), complete=False)
    if summary["status"] == "interrupted":
        check(until < horizon and summary["error"], "Invalid interruption")
        return dict(report, error=summary["error"])
    check(summary["status"] == "complete" and until == horizon and summary["accepted"] == len(rows),
          "Wrong coverage")
    report.update(rejected=summary["rejected"], restart_euler=summary["restart_euler"])
    if name.startswith("active"):
        physical = active(run)
        check(physical["q_after_action_kg_s"] is not None
              and isclose(physical["q_after_action_kg_s"], 28, rel_tol=0, abs_tol=1e-9),
              "Missing delayed command")
        report.update(event=physical["event"], bracket_width_s=physical["bracket_width_s"],
                      max_shaft_error_w=physical["max_shaft_error_w"],
                      max_fuel_error_kg_s=physical["max_fuel_error_kg_s"])
    else:
        physical = regulator(run)
        check(len(physical["plateaus"]) == 2, "Incomplete C1 plateaus")
        report.update(plateaus=physical["plateaus"], changes=physical["regulator_mode_changes"])
    return dict(report, complete=True)


def audit(runs):
    check([(r["name"], r["estimator"]) for r in runs] ==
          [(name, estimator) for name in CASES for estimator in ESTIMATORS],
          "Missing, duplicate or reordered trial")
    return {f"{r['name']}/{r['estimator']}": assess(r) for r in runs}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    reports = audit([json.loads(line) for line in parser.parse_args().source.read_text().splitlines()])
    print(json.dumps(reports, indent=2, allow_nan=False))
    raise SystemExit(0 if all(r["complete"] for r in reports.values()) else 1)
