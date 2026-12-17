"""Audit R10 decisions, hydraulic evidence, N-1 envelopes and equal-service costs."""
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import re
import sys

from reference import GEOMETRIES, GRID, OUTAGES, UNITS, available, physical, present_cost, winner

FROZEN = {
    "criteria.md": "8e47b162ebd6d2b68a948cbabf90ef57f80c698fb43bd400baf143e048db06fc",
    "reference.py": "d6a662eebe38ce4cde770542f0bd3ba46e512e54f7332c8bade3dfcb73e94bb9",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def near(value, expected, tolerance=1e-8):
    require(type(value) in (float, int) and isfinite(value)
            and abs(value - expected) <= tolerance, f"{value} != {expected} ± {tolerance}")
    return abs(value - expected)


def unique(items):
    result = {}
    for key, value in items:
        require(key not in result, f"duplicate {key}")
        result[key] = value
    return result


def outage(row):
    loss = row["outage"]
    if loss is None:
        return "nominal"
    key = loss["id"]
    expected = ({"kind": "machine", "station_id": "station", "id": key}
                if key in UNITS else {"kind": key, "id": key})
    require(key in OUTAGES[1:] and loss == expected, f"unknown outage {loss}")
    return key


def scenarios(rows):
    by_id = unique((outage(row), row) for row in rows)
    require(set(by_id) == set(OUTAGES), "incomplete contingency set")
    return by_id


def check_attempt(row, diameter, rate, strict):
    evidence = row["audit"]
    machine = evidence["machine"]
    require(evidence["mode"] == "compression" and 1 <= evidence["speed_per_s"] <= 8,
            "station mode or speed")
    point = physical(machine, diameter, rate)
    for name in ("fuel", "gross"):
        near(evidence[name], point[name])
    for name in ("pipe", "useful"):
        near(evidence[name], rate)
    near(evidence["gross"] - evidence["useful"], evidence["fuel"])
    near(evidence["entry_pa"], 3e6, 0.01)
    near(evidence["head_pa"], UNITS[machine][0], 0.01)
    pressure_error = near(evidence["pressure_pa"], point["pressure_pa"], 0.01)
    expected = {}
    if strict:
        expected["nominated_injection"] = ("entry", "max", -point["fuel"], 1e-8)
    if point["gross"] > 8:
        expected["node_injection"] = ("entry", "max", 8 - point["gross"], 1e-8)
    if point["pressure_pa"] < 3.3e6:
        expected["node_pressure"] = ("load", "min", point["pressure_pa"] - 3.3e6, 0.01)
    actual = unique((m["quantity"], m) for m in evidence["violations"])
    require(set(actual) == set(expected), f"violations {machine} {rate} {actual} != {expected}")
    for key, (node, side, margin, tol) in expected.items():
        witness = actual[key]
        require(witness["object"] == node and witness["side"] == side, "wrong limit")
        near(witness["tolerance_si"], tol, 0)
        near(witness["value_si"], margin, tol)
    require(evidence["accepted"] is (not expected), "false acceptance")
    if expected:
        require(row["status"] == "not_found" and bool(row["reason"])
                and row["eur_h"] is None, "missing refusal")
    else:
        require(row["status"] == "verified" and row["reason"] is None, "unverified cost")
        near(row["eur_h"], point["eur_h"], 1e-6)
    return pressure_error


def check_trial(trial, diameter, lost, rate, hashes, strict=False):
    near(trial["rate"], rate, 0)
    stamp = trial["problem_sha256"]
    require(re.fullmatch("[0-9a-f]{64}", stamp) and stamp not in hashes, "study fingerprint")
    hashes.add(stamp)
    rows = unique((row["audit"]["machine"], row) for row in trial["attempts"])
    require(set(rows) == set(available(lost)), "missing or unavailable machine")
    errors = [check_attempt(row, diameter, rate, strict) for row in rows.values()]
    preferred = None if strict else winner(diameter, lost, rate)
    require(trial["winner"] == preferred, f"winner {trial['winner']} != {preferred}")
    if preferred:
        near(trial["eur_h"], physical(preferred, diameter, rate)["eur_h"], 1e-6)
    else:
        require(trial["eur_h"] is None, "price without service")
    return errors


def evidence(raw):
    maxima = {}
    hashes = set()
    errors = check_trial(raw["strict"], 0.20, "nominal", 6, hashes, strict=True)
    for name, diameter in GEOMETRIES.items():
        maxima[name] = {}
        for lost, case in scenarios(raw[name]).items():
            graph = case["graph"]
            upper = 8 if available(lost) else 0
            require(graph["status"] == "bounded", "no cut")
            near(graph["upper_kg_s"], upper, 0)
            cut = [{"owner": {"kind": "entry", "id": "entry"}, "capacity_kg_s": 8}] if upper else []
            require(graph["cut"] == cut, "wrong cut")
            trials = case["trials"]
            for rate, trial in zip(GRID if upper else (), trials, strict=True):
                errors.extend(check_trial(trial, diameter, lost, rate, hashes))
            maxima[name][lost] = max((t["rate"] for t in trials if t["winner"]), default=None)
    require(len(hashes) == 55 and len(errors) == 74, "incomplete replay")
    return maxima, max(errors)


def costs(raw, maxima):
    costs_eur = {}
    for name, investment in (("unchanged", 0), ("upgrade", 4000)):
        design = raw[name]
        pv = investment / 1.1**5
        near(design["investment"], pv)
        for (year, demand), horizon in zip([(0, 6), (5, 7)], design["horizons"], strict=True):
            require(horizon["year"] == year, "wrong discount date")
            near(horizon["demand"], demand, 0)
            geometry = "larger" if investment and year == 5 else "base"
            diameter = GEOMETRIES[geometry]
            selected = winner(diameter, "nominal", demand)
            require(horizon["machine"] == selected, "different service or machine")
            cost = 100 * physical(selected, diameter, demand)["eur_h"] / 1.1**year
            near(horizon["discounted_operation"], cost, 0.001)
            pv += cost
            for lost, case in scenarios(horizon["cases"]).items():
                upper = 8 if available(lost) else 0
                best = maxima[geometry][lost]
                require(case["verified"] == best, "altered witness")
                near(case["reserve_upper"], upper - 1.1 * demand)
                if best is None:
                    require(case["reserve_margin"] is None, "margin without replay")
                else:
                    near(case["reserve_margin"], best - 1.1 * demand)
                expected = [max(0, demand - upper), max(0, demand - (best or 0))]
                for actual, ref in zip(case["unserved"], expected, strict=True):
                    near(actual, ref)
            require(horizon["worst"] == [demand, demand], "full N-1 understated")
        for expected in [pv, present_cost(bool(investment))]:
            delta = near(design["present_cost"], expected, 0.01)
            require(delta < 0.01, "discounting error reaches one cent")
        costs_eur[name] = design["present_cost"]
    return costs_eur


def audit(path):
    for name, digest in FROZEN.items():
        require(sha256(Path(__file__).with_name(name).read_bytes()).hexdigest() == digest, name)
    data = path.read_bytes()
    raw = json.loads(data, object_pairs_hook=unique)
    maxima, error = evidence(raw)
    prices = costs(raw, maxima)
    return {
        "input_sha256": sha256(data).hexdigest(),
        "frozen_sha256": FROZEN,
        "distinct_trials": 55, "configuration_replays": 74,
        "max_delivery_pressure_error_pa": error,
        "grid_witness_kg_s": maxima,
        "present_cost_eur": prices,
        "difference_eur": prices["unchanged"] - prices["upgrade"],
        "worst_unserved_kg_s_year5": [7, 7],
    }


if __name__ == "__main__":
    print(json.dumps(audit(Path(sys.argv[1])), indent=2, allow_nan=False))
