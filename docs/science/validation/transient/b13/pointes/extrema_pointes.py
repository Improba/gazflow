"""Contrôle complémentaire des minima sur les sorties complètes du protocole campagne/."""
import hashlib
import json
import math
from pathlib import Path
import sys

HOURS = set(range(3600, 86401, 3600))


def read(path, fixed):
    raw = path.read_bytes()
    rows = json.loads(raw)
    nodes = set(rows[0]["pressure_pa_abs"])
    times = [r["time_s"] for r in rows]
    if (len(nodes) != 135 or not HOURS.issubset(times) or times[-1] != 86400
            or not all(math.isfinite(b) and b > a for a, b in zip([0] + times, times))
            or fixed and times != list(range(fixed, 86401, fixed))):
        raise ValueError(f"Grille invalide {path}")
    for row in rows:
        p = row["pressure_pa_abs"]
        if (set(p) != nodes or not all(math.isfinite(v) and v > 0 for v in p.values())
                or not math.isfinite(row["linepack_kg"])):
            raise ValueError(f"État invalide {path}")
    # Identical interval for all grids. No initial sample is present in the dumps.
    return [r for r in rows if r["time_s"] >= 3600], hashlib.sha256(raw).hexdigest()


def minima(rows):
    def lowest(value):
        return min((value(row), row["time_s"]) for row in rows)
    return ({node: lowest(lambda row: row["pressure_pa_abs"][node])
             for node in sorted(rows[0]["pressure_pa_abs"])},
            lowest(lambda row: row["linepack_kg"]))


def difference(left, right):
    def delta(a, b):
        return dict(delta=a[0] - b[0], left_s=a[1], right_s=b[1])
    if left[0].keys() != right[0].keys():
        raise ValueError("Jeux de nœuds distincts")
    pressure = max((dict(node=n, **delta(v, right[0][n])) for n, v in left[0].items()),
                   key=lambda row: abs(row["delta"]))
    return dict(pressure_pa=pressure, stock_kg=delta(left[1], right[1]))


def report(root):
    for ramp in ("r001", "r1", "r5", "r10"):
        cases = {"ref75": 75, "ref150": 150, "a1800-run1": None}
        if ramp == "r001":
            cases["a300-run1"] = None
        for case, fixed in cases.items():
            rows, digest = read(root / ramp / case / "samples.json", fixed)
            complete = minima(rows)
            hourly = minima([r for r in rows if r["time_s"] in HOURS])
            if case == "ref75":
                reference = complete
            yield dict(ramp=ramp, case=case, sha256=digest, samples=len(rows),
                       hourly_minus_full=difference(hourly, complete),
                       full_minus_ref75=difference(complete, reference))


if __name__ == "__main__":
    print(json.dumps(list(report(Path(sys.argv[1]))), indent=2, allow_nan=False))
