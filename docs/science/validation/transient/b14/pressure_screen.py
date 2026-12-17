"""Reproduce the second stationary choice from its log. No trajectory input."""
from collections import defaultdict
from itertools import product
from pathlib import Path
import argparse
import json
import re

from screen import ranking

COUNTS = {(11, False): 550, (11, True): 250, (40, False): 33, (40, True): 33}


def eligible(row, point):
    return point["ok"] and ranking(dict(row, **{"pass": True, "points": [point]})) is not None


def validate_trials(row):
    """Audit the pressure increments and stop after the first infeasible level."""
    initial = row["settings"]["pressure_bar"]
    levels = (0, -1, 1) if row["outage"] else (0, -1, 1, 3)
    offsets = {0: (0,), -1: range(-6, 1), 1: range(7), 3: range(17)}
    points = iter(row["points"])
    for level in levels:
        found = False
        for offset in ((0,) if row["size"] == 40 else offsets[level]):
            bar = initial + 0.25 * offset
            if bar >= 70:
                continue
            point = next(points, None)
            if point is None or point["percent"] != level or point["bar"] != bar:
                raise ValueError("Missing or reordered pressure trial")
            found |= eligible(row, point)
        if not found:
            break
    if next(points, None) is not None or found != row["pass"]:
        raise ValueError("Unexpected pressure trial or inconsistent stop")


def best_controls(row):
    """Retain the monotone pressure law with greatest minimum pressure reserve."""
    settings = row["settings"]
    levels = [-1, 0, 1] if row["outage"] else [-1, 0, 1, 3]
    feasible = defaultdict(list)
    for point in row["points"]:
        level = point["percent"]
        if level not in levels:
            raise ValueError("Unexpected demand")
        if eligible(row, point):
            feasible[level].append(point)
    if row["pass"] != all(feasible[level] for level in levels):
        raise ValueError("Stationary decisions disagree")
    best = None
    for points in product(*(feasible[level] for level in levels)):
        pressures = tuple(p["bar"] for p in points)
        if pressures[1] != settings["pressure_bar"]:
            raise ValueError("Mismatched anchor")
        if pressures != tuple(sorted(pressures)):
            continue
        score = ranking(dict(row, points=points))
        if best is None or score > best["score"]:
            best = dict(index=row["index"], settings=settings, pressures=pressures, score=score)
    return best


def read_controls(path):
    records = {key: {} for key in COUNTS}
    seen = {key: set() for key in COUNTS}
    with path.open(encoding="utf-8") as log:
        for line in log:
            if m := re.match(r"^(?:test [^ ]+ \.\.\. )?B14-CONTROL (.*)$", line):
                row = json.loads(m.group(1))
                key = row["size"], row["outage"]
                index = row["index"]
                if key not in records or index in records[key]:
                    raise ValueError("Unknown combination or repeated control")
                params = tuple(row["settings"][k] for k in ("pressure_bar", "factor", "rpm1", "rpm2"))
                if params in seen[key]:
                    raise ValueError("Repeated setting")
                seen[key].add(params)
                validate_trials(row)
                records[key][index] = best_controls(row)
    if any(set(records[key]) != set(range(count)) for key, count in COUNTS.items()):
        raise ValueError("Incomplete matrix")
    return records


def choose(records, size):
    normal, outage = (filter(None, records[size, flag].values()) for flag in [False, True])
    for a, b in product(normal, outage):
        if a["settings"]["factor"] != b["settings"]["factor"]:
            continue
        if size == 40 and a["settings"] != b["settings"]:
            continue
        score = tuple(map(min, zip(a["score"], b["score"])))
        yield score, a, b


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    records = read_controls(parser.parse_args().log)
    for key, rows in records.items():
        print(key, "trials", len(rows), "strict", sum(1 for row in rows.values() if row))
    for size in (11, 40):
        ordered = sorted(choose(records, size),
                         key=lambda item: (-item[0][0], -item[0][1], item[1]["index"], item[2]["index"]))
        print(size, "pairs", len(ordered))
        for candidate in ordered[:3]:
            print(json.dumps(candidate, ensure_ascii=False))


if __name__ == "__main__":
    main()
