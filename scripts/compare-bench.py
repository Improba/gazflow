#!/usr/bin/env python3
"""Compare matching Criterion median estimates from the base and candidate revisions."""
import argparse
import json
import math
from pathlib import Path


def medians(directory):
    measurements = {}
    for path in directory.glob("**/new/estimates.json"):
        name = path.parent.parent.relative_to(directory).as_posix()
        median = json.loads(path.read_text())["median"]["point_estimate"]
        if not math.isfinite(median) or median <= 0:
            raise ValueError(f"{name}: invalid median {median}")
        measurements[name] = median
    if not measurements:
        raise ValueError(f"{directory}: no Criterion estimates")
    return measurements


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--base", type=Path)
    args = parser.parse_args()
    candidate = medians(args.candidate)
    baseline = medians(args.base) if args.base is not None else {}
    failed = False
    for name in sorted(baseline.keys() | candidate.keys()):
        if name not in candidate:
            print(f"{name}: tracked benchmark missing")
            failed = True
        elif name not in baseline:
            print(f"{name}: initial median {candidate[name]:.0f} ns")
        else:
            ratio = candidate[name] / baseline[name]
            print(f"{name}: {baseline[name]:.0f} ns -> {candidate[name]:.0f} ns ({ratio-1:+.1%})")
            failed |= ratio > 1.20
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
