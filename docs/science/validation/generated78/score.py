"""Audit the entire generated78 matrix. Exit 1 if any criterion fails."""
import argparse
from collections import Counter
from copy import deepcopy
import gzip
import hashlib
import json
import math
from pathlib import Path
import sys

import generate

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "holdout69"))
import loop

DIGEST = "61b660da8bfd7d5498e554e98e5b7b23087863fe27e5a044f774beb2ab5d6dd7"
CHANGES = ("baseline", "relabel", "reverse", "combined", "half", "double", "invert")
GAPS = {"pressure_pa": 0.001, "flow_kg_s": 1e-8, "inventory_kg": 1e-7}
AUDIT = {"step_kg": 1e-7, "cumulative_kg": 1e-7, "node_kg_s": 1e-8}


def unique(pairs):
    values = dict(pairs)
    if len(values) != len(pairs):
        raise ValueError("duplicate key")
    return values


def inputs():
    data = (HERE / "inputs.jsonl").read_bytes()
    if data != generate.archive().encode() or hashlib.sha256(data).hexdigest() != DIGEST:
        raise ValueError("reserved input mismatch")
    cases = {case["id"]: case for case in generate.generate()}
    if len(cases) != 24:
        raise ValueError("incomplete case set")
    return cases


def records(path):
    opener = gzip.open if path.suffix == ".gz" else open
    with opener(path, "rt", encoding="utf-8") as stream:
        return [json.loads(line[4:], object_pairs_hook=unique)
                for line in stream if line.startswith("G78 ")]


def assess(values, limits):
    if values.keys() != limits.keys():
        raise ValueError("incomplete metrics")
    if any(type(x) not in (int, float) or not math.isfinite(x) or x < 0
           for x in values.values()):
        raise ValueError("invalid maximum")
    return [k for k in limits if values[k] > limits[k]]


def explicit_leaves(case):
    """Expose the zero-flow boundary at unforced leaves to the generic scorer."""
    degree = Counter(e[k] for e in case["network"]["edges"] for k in ("from", "to"))
    initial = case["conditions"][0]
    controlled = initial["mass_injection_kg_s"].keys() | initial["pressure_pa_abs"].keys()
    zero = {n: 0. for n in degree if degree[n] == 1 and n not in controlled}
    if not zero:
        return case
    copy = deepcopy(case)
    for row in copy["conditions"]:
        row["mass_injection_kg_s"].update(zero)
    return copy


def score(rows, *, tight=False):
    cases = inputs()
    observed = {}
    for row in rows:
        # Primary records predate the secondary tolerance label.
        if row.get("relative_tolerance", 1e-8) != (1e-10 if tight else 1e-8):
            raise ValueError("unexpected Newton tolerance")
        key = row["id"], row["change"]
        if key in observed or key[0] not in cases or key[1] not in CHANGES:
            raise ValueError(f"duplicate or unknown run {key}")
        observed[key] = row
    if len(observed) != len(cases)*len(CHANGES):
        raise ValueError("missing runs")

    report = {}
    for name, case in cases.items():
        results = report[name] = {}
        for change in CHANGES:
            record = observed[name, change]
            failed = []
            result = results[change] = {"failed": failed}
            if "error" in record:
                failed.append("incomplete")
                result["error"] = record["error"]
                continue
            result["audit"] = record["audit"]
            audit = record["audit"].copy()
            reversal = audit.pop("reversal")
            if reversal is not True:
                failed.append("reversal")
            failed.extend(assess(audit, AUDIT))
            if change == "baseline":
                try:
                    ports = explicit_leaves(case)
                    analytical = result["analytical"] = loop.score(ports, record["rows"])
                except ValueError as exc:
                    failed.append("invalid analytical comparison")
                    result["error"] = str(exc)
                    continue
                if analytical["failed"]:
                    failed.append("signals")
                if analytical["inventory_kg"] > 0.001:
                    failed.append("inventory_kg")
                if ports is not case:
                    try:
                        result["implicit_zero_diagnostic"] = loop.score(case, record["rows"])
                    except ValueError as exc:
                        result["implicit_zero_diagnostic"] = {"error": str(exc)}
            elif "error" in observed[name, "baseline"]:
                failed.append("missing baseline")
            else:
                gaps = result["gap"] = dict(zip(GAPS, record["gap"], strict=True))
                failed.extend(assess(gaps, GAPS))
    return report


def pair_status(run):
    if "incomplete" in run["failed"]:
        return "S"
    if "missing baseline" in run["failed"]:
        return "U"
    return "F" if run["failed"] else "P"


def summary(report, *, tight=False):
    """Produce the two tables in the report without discarding failed runs."""
    lines = ["| Change | Pairs | Within gap budgets | Pressure (Pa) | Flow (kg/s) | Mass (kg) |",
             "|---|---:|---:|---:|---:|---:|"]
    for change in CHANGES[1:]:
        gaps = [c[change]["gap"] for c in report.values() if "gap" in c[change]]
        passed = sum(not assess(g, GAPS) for g in gaps)
        maxima = [f"{max(g[k] for g in gaps):.3g}" if gaps else "n/a" for k in GAPS]
        lines.append(f"| {change} | {len(gaps)} | {passed} | " + " | ".join(maxima) + " |")
    lines += ["", "| Case | Signals over budget | Peak error | Overshoot | Mass error (kg) |",
              "|---|---:|---:|---:|---:|"]
    if tight:
        lines[-2] += " Six variants |"
        lines[-1] += "---|"
    for name, case in report.items():
        a = case["baseline"].get("analytical")
        if not a:
            lines.append(f"| {name} | unavailable | n/a | n/a | n/a |")
        else:
            lines.append(f"| {name} | {len(a['failed'])}/{a['signals']} | {a['relative']:.3%} | "
                         f"{a['overshoot']:.3%} | {a['inventory_kg']:.6f} |")
        if tight:
            status = "".join(pair_status(case[k]) for k in CHANGES[1:])
            lines[-1] += f" `{status[:3]} {status[3:]}` |"
    return "\n".join(lines)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", nargs="?", type=Path, default=HERE / "trace.log.gz")
    parser.add_argument("--summary", action="store_true", help="print Markdown tables")
    parser.add_argument("--tight", action="store_true", help="require the 1e-10 control")
    args = parser.parse_args()
    report = score(records(args.path), tight=args.tight)
    print(summary(report, tight=args.tight) if args.summary else json.dumps(report, indent=2, allow_nan=False))
    raise SystemExit(int(any(run["failed"] for case in report.values() for run in case.values())))
