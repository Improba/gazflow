"""Validate the full replay, export the recorded diagnostics and score transfer."""
import json
from itertools import product
from math import isfinite
from pathlib import Path
import sys


def score(log):
    main, transfer = {}, {}
    for line in log.splitlines():
        if "FRONT104 " in line:
            row = json.loads(line.split("FRONT104 ")[1])
            group = main
            key = (round(row["tin"], 3), row["cells"], row["steps"])
        elif "TRANSFER104 " in line:
            row = json.loads(line.split("TRANSFER104 ")[1])
            group = transfer
            key = (row["name"], row["cells"])
        else:
            continue
        if key in group or not all(isfinite(x) for x in row.values() if isinstance(x, float)):
            raise ValueError(f"duplicate or nonfinite record {key}")
        group[key] = row
    if main.keys() != set(product([273.77, 285, 300, 315], [1, 4, 8, 16, 32, 64], [16, 32, 64])):
        raise ValueError("incomplete or unexpected front cases")
    if transfer.keys() != {("fork", 3), ("fork", 72), ("diamond", 4), ("diamond", 88)}:
        raise ValueError("incomplete or unexpected transfer cases")
    if "test result: ok." not in log or "FAILED" in log:
        raise ValueError("missing successful Rust test run")

    failures = []
    for group in [main, transfer]:
        for key, r in group.items():
            if "refusal_step" in r:
                failures.append((key, "refused"))
                continue
            r["final_screen"] = max(abs(r["d"]), abs(r["e"])) <= 1000
            r["peak_screen"] = max(r["peak_d"], r["peak_e"]) <= 1000

    def improved(before, after):
        for k in ("d", "e"):
            if not abs(after[k]) < abs(before[k]):
                failures.append((after, k))

    if not failures:
        for t in (273.77, 285, 315):
            improved(main[t, 1, 64], main[t, 64, 64])
        improved(transfer["fork", 3], transfer["fork", 72])
        improved(transfer["diamond", 4], transfer["diamond", 88])
    return {"pipe": list(main.values()), "networks": list(transfer.values()),
            "refusals_or_failed_improvements": failures}


if __name__ == "__main__":
    result = score(Path(sys.argv[1]).read_text())
    print(json.dumps(result, allow_nan=False, sort_keys=True))
    if result["refusals_or_failed_improvements"]:
        sys.exit("Unresolved run or unconfirmed improvement")
