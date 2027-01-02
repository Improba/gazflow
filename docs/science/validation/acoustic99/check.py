"""Audit every known trajectory against the analytical one-pipe reduction."""

import argparse
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "holdout97"))
import score

HZ = 32
LIMITS = {"p": 1e-6, "q": 1e-9, "kg": 1e-7, "balance": 1e-7}


def audit(lines):
    cases = score.inputs()
    traces = {key: [] for key in cases}
    mappings = {key: score.projection(case) for key, case in cases.items()}
    maxima = dict.fromkeys(LIMITS, 0.)
    for line in lines:
        if not line.startswith("A99 "):
            continue
        name, time, values, balance = json.loads(line[4:], object_pairs_hook=score.unique)
        series = traces[name]
        if time != len(series)/HZ or time > 8:
            raise ValueError(f"{name}: wrong calendar")
        exact = score.project(mappings[name], score.reference(cases[name], time))
        if values.keys() != exact.keys():
            raise ValueError(f"{name}: wrong probes")
        for key, value in [*values.items(), ("balance", balance)]:
            if type(value) not in (int, float) or not math.isfinite(value):
                raise ValueError(f"{name}: invalid {key}")
            unit = key.split(".")[0]
            maxima[unit] = max(maxima[unit], abs(value-exact.get(key, 0.)))
        series.append(values)
    reports = {}
    for name, trace in traces.items():
        if len(trace) != 8*HZ+1:
            raise ValueError(f"{name}: missing samples")
        reports[name] = score.analytical(cases[name], trace, HZ)
    failures = {name: r["failed"] for name, r in reports.items() if r["failed"]}
    return dict(graphs=len(cases), dates_per_graph=8*HZ+1,
                signals=sum(len(r["probes"]) for r in reports.values()),
                maxima=maxima, failures=failures,
                passed=not failures and all(maxima[k] <= v for k, v in LIMITS.items()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    with parser.parse_args().log.open() as stream:
        report = audit(stream)
    print(json.dumps(report, indent=2, allow_nan=False))
    sys.exit(0 if report["passed"] else 1)
