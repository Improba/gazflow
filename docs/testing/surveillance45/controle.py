"""Recheck decisions, register evidence and denominators from the saved CLI traces."""
import json
from pathlib import Path
import sys

from index import PORTS, check, score


def summary(results, faults, mode):
    group = [results[f"{i}-{fault}-{mode}"] for i in range(2) for fault in faults]
    episodes = [e for row in group for e in row["episodes"]]
    return dict(minutes=20 * len(group), negative_minutes=14 * len(group),
                episodes=len(episodes),
                located=sum(1 for e in episodes if e and e["resolved"] == e["expected"]),
                missed=sum(e is None for e in episodes),
                ambiguous=sum(len(r["ambiguous"]) for r in group),
                false_minutes=sum(len(r["false_minutes"]) for r in group),
                abstained=sum(len(r["abstentions"]) for r in group))


def audit(folder):
    expected = json.loads((Path(__file__).parent / "resultats.json").read_text())
    check(len(expected) == 35, "Incomplete campaign")
    for mode, scores in expected.items():
        req = json.loads((folder / f"{mode}.json").read_text())
        result = json.loads((folder / f"{mode}.result.json").read_text())
        rows = result["receipts"]
        check(len(rows) == 20, mode)
        windows = [(1, 3, "down"), (6, 8, "down")]
        if "-" in mode:
            seed, fault, kind = mode.split("-")
            i = int(seed)
            windows = [(3+i, 5+i, "up"), (9+i, 11+i, "down")]
            if kind == "meters":
                twin = json.loads((folder / f"{seed}-{fault}-registers.json").read_text())
                for key in ("events", "sensors"):
                    field = "sensor" if key == "events" else "id"
                    twin["archive"][key] = [row for row in twin["archive"][key]
                                           if not row[field].startswith("total_")]
                check(twin == req, mode)
        check(score(rows, req["first_utc_ms"], windows) == scores, mode)
        for minute, row in enumerate(rows):
            if mode.endswith("-meters"):
                check("register_checks" not in row, mode)
                continue
            checks = row["register_checks"]
            check(set(checks) == set(PORTS), mode)
            if "-" not in mode:
                continue
            reference = dict.fromkeys(PORTS, "consistent")
            if 15 <= minute <= 17:
                for port in PORTS:
                    if fault in (port, "multiple"):
                        reference[port] = "conflict"
            if fault == "late" and minute in (4, 5, 10, 11):
                reference["middle"] = "unavailable"
            if fault == "reset" and minute in (4, 10):
                reference["middle"] = "unavailable"
            if fault == "outage" and minute in (4, 5, 10, 11, 12):
                reference = dict.fromkeys(PORTS, "unavailable")
            check(reference == checks, f"{mode} / {minute}")
    for faults in [("entry", "middle", "exit", "multiple"), ("shared",), ("late", "reset", "outage")]:
        for kind in ("meters", "registers"):
            print(faults, kind, summary(expected, faults, kind))


if __name__ == "__main__":
    audit(Path(sys.argv[1]))
