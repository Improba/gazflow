"""Generate counterfactual input pairs and score actual replay-shift receipts."""
import argparse
from copy import deepcopy
import json
from pathlib import Path
import subprocess

PORTS = ("entry", "middle", "exit")
MINUTE = 60000


def check(ok, reason):
    if not ok:
        raise ValueError(reason)


def with_registers(request, flows, fault=None):
    """Add independently observed, forward-only cumulative masses."""
    result = deepcopy(request)
    first = result["first_utc_ms"]
    archive = result["archive"]
    sample = next(s for s in archive["sensors"] if s["id"] == "stock_up")
    for port in PORTS:
        key = "total_" + port
        archive["sensors"].append(dict(sample, id=key, location=key))
        total = 120000.
        for minute in range(-1, 20):
            if minute >= 0:
                rate = flows[minute][port]
                if fault == "shared" and port == "exit" and 15 <= minute <= 17:
                    rate -= .9
                total += 60 * rate
            measured = first + minute * MINUTE
            delay = 3800
            if fault == "outage" and minute in (4, 10, 11):
                continue
            if port == "middle" and minute in (4, 10):
                if fault == "late":
                    delay = 5001
                if fault == "reset":
                    total = 0.
            archive["events"].append(dict(
                id=f"{key}/{minute}", sensor=key, measured_utc_ms=measured,
                received_utc_ms=measured + delay, revision=1, quality="good",
                value=total, window_start_utc_ms=None, uncertainty_stddev=.1))
    return result


def dynamic(request, seed, fault):
    """Two varying physical stores, two loss episodes and a separate meter fault."""
    result = deepcopy(request)
    first = result["first_utc_ms"]
    events = result["archive"]["events"]
    stocks = [5502., 5409.]
    flows = []
    windows = [(3 + seed, 5 + seed, "up"), (9 + seed, 11 + seed, "down")]
    for m in range(20):
        entry = 10. + ((3 * m + seed) % 7) / 5.
        increments = [((m + seed) % 3 - 1) * 3., ((2 * m + seed) % 5 - 2) * 2.]
        for k in range(2):
            stocks[k] += increments[k]
        losses = [.55 + .1 * seed if a <= m <= b else 0. for a, b, _ in windows]
        middle = entry - increments[0] / 60. - losses[0]
        exit_rate = middle - increments[1] / 60. - losses[1]
        flows.append(dict(entry=entry, middle=middle, exit=exit_rate))
        values = dict(flows[-1], stock_up=stocks[0], stock_down=stocks[1],
                      custody=exit_rate, check_exit=exit_rate, demand=exit_rate,
                      buffer_use=exit_rate - (.1 if m % 2 == 0 else -.1))
        if 15 <= m <= 17:
            if fault in ("entry", "multiple"):
                values["entry"] += .9
            if fault in ("middle", "multiple"):
                values["middle"] -= .9
            if fault in ("exit", "multiple", "shared"):
                for key in ("exit", "custody", "check_exit", "buffer_use"):
                    values[key] -= .9
        for e in events:
            if e["measured_utc_ms"] == first + m * MINUTE and e["sensor"] in values:
                e["value"] = values[e["sensor"]]
    return result, with_registers(result, flows, fault), windows


def evaluate(request, windows, directory, name, binary):
    path = directory / (name + ".json")
    db = path.with_suffix(".sqlite")
    check(not db.exists(), "Use a fresh output directory")
    path.write_text(json.dumps(request, allow_nan=False, separators=(",", ":")))

    def invoke(*args):
        return json.loads(subprocess.check_output([binary, "replay-shift", path, db, *args]))

    prefix = invoke("24")
    report = invoke()
    check(report["schedule_complete"] and report["cycles"] == len(report["receipts"]) == 20
          and report["restored_actions"] == 24 and not report["pending_acknowledgements"]
          and prefix["receipts"] == report["receipts"][:12]
          and prefix["pending_acknowledgements"] == 1, "Incomplete replay")
    path.with_suffix(".result.json").write_text(json.dumps(report, allow_nan=False))
    return score(report["receipts"], request["first_utc_ms"], windows)


def score(rows, first, windows):
    alerts = {}
    negatives = set(range(20))
    for minute, item in enumerate(rows):
        check(item["issued_utc_ms"] == first + MINUTE * minute, "Out-of-order receipt")
        if item["verdict"] in ("alarm", "ambiguous"):
            alarm, = [a for a in item["assessment"]["alarms"] if a["kind"] == "simulated_loss"]
            alerts[minute] = alarm["location"]["resolved"]
    episodes = []
    for start, end, zone in windows:
        negatives.difference_update(range(start, end + 1))
        minute = next((m for m in range(start, end + 1) if m in alerts), None)
        if minute is None:
            episodes.append(None)
            continue
        delay = rows[minute]["received_utc_ms"] - first - MINUTE * start
        episodes.append(dict(expected=zone, resolved=alerts[minute], from_close_ms=delay,
                             from_start_ms=delay + MINUTE))
    return dict(episodes=episodes, false_minutes=sorted(negatives.intersection(alerts)),
                abstentions=[i for i, row in enumerate(rows) if row["verdict"] == "abstain"],
                ambiguous=[m for m, location in alerts.items() if not location])


def campaign(source, target, binary):
    target.mkdir()
    results = {}
    for mode in ("common", "late", "missing"):
        original = json.loads((source / (mode + ".json")).read_text())
        windows = [(1, 3, "down"), (6, 8, "down")]
        flows = [dict(entry=11., middle=11., exit=10.1 if 1 <= m <= 3 or 6 <= m <= 8 else 11.)
                 for m in range(20)]
        improved = with_registers(original, flows)
        results[mode] = evaluate(improved, windows, target, mode, binary)
        check(not results[mode]["false_minutes"] and all(
            e and e["resolved"] == "down" for e in results[mode]["episodes"]), mode)
    base = json.loads((source / "buffer.json").read_text())
    for seed in range(2):
        for fault in ("entry", "middle", "exit", "multiple", "shared", "late", "reset", "outage"):
            before, after, windows = dynamic(base, seed, fault)
            for label, request in (("meters", before), ("registers", after)):
                name = f"{seed}-{fault}-{label}"
                results[name] = evaluate(request, windows, target, name, binary)
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("source", "target", "binary"):
        parser.add_argument(key, type=Path)
    print(json.dumps(campaign(**vars(parser.parse_args())), indent=2))
