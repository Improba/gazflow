"""Paired change in closure at fixed spatial and temporal resolution."""
import json
from pathlib import Path
import sys

BASE = Path(__file__).resolve().parent.parent / "front104"
sys.path.insert(0, str(BASE))
from score import score  # noqa: E402


def compare(log):
    if "FRONT104 " in log or "TRANSFER104 " in log:
        raise ValueError("use a dedicated front109 replay log")
    # Reuse the completeness and pressure screens. The earlier mesh trend
    # is not a prediction for the new closure at fixed resolution.
    new = score(log.replace("FRONT109 ", "FRONT104 ").replace("TRANSFER109 ", "TRANSFER104 "))
    del new["refusals_or_failed_improvements"]
    old = json.loads((BASE / "results.json").read_text())
    failures = []
    for group in ("pipe", "networks"):
        pipe = group == "pipe"

        def key(r):
            if pipe:
                return r["tin"], r["cells"], r["steps"]
            return r["name"], r["cells"]

        before = {key(r): r for r in old[group]}
        if len(before) != len(old[group]) or before.keys() != {key(r) for r in new[group]}:
            raise ValueError("inconsistent reference grid")
        new[group].sort(key=key)
        for row in new[group]:
            k = key(row)
            if "refusal_step" in row:
                failures.append([k, "refused"])
                continue
            if set(row) != set(before[k]):
                raise ValueError(f"unexpected diagnostics for {k}")
            for value in ("d", "e"):
                if row["peak_" + value] < abs(row[value]):
                    raise ValueError(f"peak excludes final {value} for {k}")
            for screen in ("final_screen", "peak_screen"):
                if before[k][screen] and not row[screen]:
                    failures.append([k, screen])
            if not pipe or (k[0] != 300 and k[1:] == (1, 64)):
                for value in ("d", "e"):
                    if abs(row[value]) >= abs(before[k][value]):
                        failures.append([k, value])
    new["failures"] = failures
    return new


if __name__ == "__main__":
    result = compare(Path(sys.argv[1]).read_text())
    print(json.dumps(result, sort_keys=True, allow_nan=False))
    if result["failures"]:
        sys.exit("Unresolved comparison or failed prediction")
