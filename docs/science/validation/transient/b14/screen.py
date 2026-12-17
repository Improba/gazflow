"""Audit the bounded stationary B14-BIS search, independently of the 24-hour test."""
import argparse
from itertools import product
import json
from pathlib import Path
import re

from check_active_day import ACTIVE, finite

SIZES = {(11, False): 72, (11, True): 60, (40, False): 6, (40, True): 6}


def read_screen(path):
    records = {key: {} for key in SIZES}
    with path.open(encoding="utf-8") as log:
        for line in log:
            if m := re.match(r"^(?:test [^ ]+ \.\.\. )?B14-SCREEN (.*)$", line):
                row = json.loads(m.group(1))
                key = row["size"], row["outage"]
                index = row["index"]
                if key not in records or index in records[key]:
                    raise ValueError(f"Unknown or repeated setting {key} {index}")
                points = row["points"]
                if not points or [p["hour"] for p in points] != [0, 6, 18][:len(points)]:
                    raise ValueError("Missing or reordered steady case")
                if any(not p["ok"] for p in points[:-1]) or row["pass"] != points[-1]["ok"]:
                    raise ValueError("Inconsistent stop at first refusal")
                if row["pass"] and len(points) != 3:
                    raise ValueError("Incomplete screening")
                records[key][index] = row
    if any(set(records[key]) != set(range(count)) for key, count in SIZES.items()):
        raise ValueError("Incomplete matrix")
    return records


def ranking(row):
    if not row["pass"]:
        return None
    names = ACTIVE[row["size"]]
    if row["size"] == 11 and row["outage"]:
        names = names[1:]
    pressures, surge = [], []
    for p in row["points"]:
        if p["issues"] or not finite(p["pressure"][1]) or p["pressure"][1] <= 0:
            return None
        pressures.append(p["pressure"][1])
        for name in names:
            machine = p["machines"][name]
            if (machine["mode"] != "compression" or machine["equation"] != "setpoint"
                    or not all(finite(machine[k]) and machine[k] > 0
                               for k in ("inlet", "outlet", "surge", "choke", "power"))):
                return None
            surge.append(machine["surge"])
    return min(pressures), min(surge)


def pairs(records, size):
    for normal, outage in product(records[size, False].values(), records[size, True].values()):
        first, second = normal["settings"], outage["settings"]
        if first["factor"] != second["factor"]:
            continue
        if size == 40 and first["rpm2"] != second["rpm2"]:
            continue
        if (a := ranking(normal)) and (b := ranking(outage)):
            yield min(a[0], b[0]), min(a[1], b[1]), normal["index"], outage["index"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    records = read_screen(parser.parse_args().log)
    for key, rows in records.items():
        valid = sum(row["pass"] for row in rows.values())
        strict = sum(ranking(row) is not None for row in rows.values())
        print(key, "trials", len(rows), "valid", valid, "positive reserves and setpoints", strict)
    for size in ACTIVE.keys() - {135}:
        ranked = sorted(pairs(records, size), key=lambda values: (-values[0], -values[1], *values[2:]))
        print(size, "pairs", len(ranked))
        for pressure, surge, a, b in ranked[:5]:
            print("min Pa", pressure, "min surge J/kg", surge, "indices", a, b,
                  records[size, False][a]["settings"], records[size, True][b]["settings"])


if __name__ == "__main__":
    main()
