"""Audit the three CLI runs per scenario. Incident windows are scoring data only."""
import hashlib
import json
from pathlib import Path
import sys

MODES = ("base", "backup", "counter", "buffer", "late", "missing", "common")
LONG = [(2, 4), (10, 12), (14, 16), (23, 26)]
SHORT = [(1, 3), (6, 8)]


def check(ok, case):
    if not ok:
        raise ValueError(f"{case}: inconsistent or incomplete replay")


def score(root, mode):
    source = (root / f"{mode}.json").read_bytes()
    request = json.loads(source)
    prefix, result, repeat = [
        json.loads((root / f"{mode}-{stage}.json").read_text())
        for stage in ("prefix", "out", "replay")
    ]
    n, windows = (30, LONG) if mode in MODES[:2] else (20, SHORT)
    first = request["first_utc_ms"]
    steps = 2 * n + 2
    for report, committed, restored in (
        (prefix, 24, 0), (result, steps, 24), (repeat, steps, steps)
    ):
        check(report["schema"] == "gazflow-shift-result/v1"
              and report["input_sha256"] == hashlib.sha256(source).hexdigest()
              and report["committed_actions"] == committed
              and report["restored_actions"] == restored
              and report["cycles"] == (12 if committed == 24 else n)
              and report["schedule_complete"] is (committed == steps)
              and report["pending_acknowledgements"] == int(committed == 24), mode)
    rows = result["receipts"]
    check(len(request["actions"]) == steps and len(rows) == n
          and prefix["receipts"] == rows[:12]
          and repeat == dict(result, restored_actions=steps), mode)
    alerts, expired, unknown, ambiguous = [], [], [], []
    for m, r in enumerate(rows):
        issued = first + 60000 * m
        delay = {1: 127, 2: 67, 24: 96, 25: 38}.get(m, 7)
        check(r["issued_utc_ms"] == issued and r["assessment"]["utc_ms"] == issued
              and r["received_utc_ms"] == issued + 1000 * delay
              and r["verdict"] in ("alarm", "ambiguous", "abstain", "clear"), mode)
        if delay > 60:
            check(not r["withdrawals_kg_s"], mode)
        if r["plan_at_reception"] == "expired":
            expired.append(m)
        if r["verdict"] in ("alarm", "ambiguous"):
            alerts.append(m)
        if r["verdict"] == "ambiguous":
            ambiguous.append(m)
        if r["verdict"] == "abstain":
            unknown.append(m)
    check(1 in expired and 2 in expired, mode)
    delays = []
    negatives = set(range(n))
    for start, end in windows:
        negatives.difference_update(range(start, end + 1))
        hit = next((i for i in alerts if start <= i <= end), None)
        delays.append(None if hit is None else
                      (rows[hit]["received_utc_ms"] - first) // 1000 - 60 * start)
    return dict(receipts=n, expired=expired, alerts=alerts, ambiguous=ambiguous,
                abstentions=len(unknown), negative_minutes=len(negatives),
                false_minutes=sorted(negatives.intersection(alerts)),
                reception_s=delays)


if __name__ == "__main__":
    print(json.dumps({key: score(Path(sys.argv[1]), key) for key in MODES}, indent=2))
