"""Run D14 against two local builds or verify an existing JSONL log."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from paires59 import inspect_run, measure, require


def schedule(profile):
    for law in ("isothermal", "thermal_relaxation"):
        for pair in range(1 if profile else 9):
            for arm in (("after", "before") if pair % 2 else ("before", "after")):
                yield law, pair, arm


def key(law, pair):
    return law, "embedded", pair, "default"


def analyze(rows, profile=False):
    binaries, inputs, proof, samples = {}, None, {}, {}
    for expected, row in zip(schedule(profile), rows, strict=True):
        law, pair, arm = expected
        require(row["arm"] == arm, "Wrong execution order")
        detail = row["record"]["detail"]
        timing = detail.get("timing")
        require(("timing" in detail) == profile, "Wrong instrumentation")
        if profile:
            # Keep the original record intact for independent reanalysis.
            remaining = {k: v for k, v in detail.items() if k != "timing"}
            row = dict(row, record=dict(row["record"], detail=remaining))
        (case, binary), result, cost = inspect_run(
            row, key(law, pair), check_default=True, workers=1
        )
        if inputs is None:
            inputs = case
        require(inputs == case, "Input changed")
        require(binaries.setdefault(arm, binary) == binary, "Binary changed")
        require(proof.setdefault(law, result) == result, "Trajectory or counters changed")
        group = samples.setdefault(law, {"before": [], "after": []})
        if profile:
            require(timing["sample_bytes"] > 0, "Empty output")
            group[arm] = timing
        elif pair:
            group[arm].append(cost["duration_ms"])
    require(len(set(binaries.values())) == 2, "Two different builds required")
    if not profile:
        for group in samples.values():
            ratios = [b / a for a, b in zip(group["before"], group["after"], strict=True)]
            group["paired_ratio_min_median_max"] = [min(ratios), median(ratios), max(ratios)]
            group["median_ms"] = {k: median(group[k]) for k in ("before", "after")}
            group["within_budget"] = group["median_ms"]["after"] < 2000
            group["within_regression_limit"] = group["median_ms"]["after"] <= 1.2 * group["median_ms"]["before"]
    return dict(inputs=inputs, binaries=binaries, identities=proof, samples=samples)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--run", nargs=2, type=Path, metavar=("BEFORE", "AFTER"))
    parser.add_argument("--profile", action="store_true")
    args = parser.parse_args()
    if args.run:
        # Reusing a Cargo target directory across worktrees can yield a stale build.
        require(len({sha256(path.read_bytes()).digest() for path in args.run}) == 2,
                "Two different builds required before timing")
        with args.log.open("x") as stream:
            for law, pair, arm in schedule(args.profile):
                binary = args.run[arm == "after"]
                row = measure(binary, key(law, pair), workers=1)
                print(json.dumps(dict(row, arm=arm), allow_nan=False), file=stream, flush=True)
    with args.log.open() as stream:
        report = analyze(map(json.loads, stream), args.profile)
    print(json.dumps(report, indent=2, allow_nan=False))
    if not args.profile and not all(s["within_regression_limit"] for s in report["samples"].values()):
        sys.exit("D14 regression exceeds 20%")


if __name__ == "__main__":
    main()
