#!/usr/bin/env python3
"""Write independent synthetic observations and truth, with an immutable split."""
import argparse
import hashlib
import json
import math
import random
from pathlib import Path

SECTIONS = ("amont", "milieu", "aval")
REGIME_SCALE = {"stable": 1.0, "transition": 2.4, "pointe": 4.2}


def encode(path, data):
    with path.open("x", encoding="utf-8") as stream:
        json.dump(data, stream, ensure_ascii=False, sort_keys=True, indent=2)
        stream.write("\n")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pressure(regime, step):
    return 6_000_000 + REGIME_SCALE[regime] * (
        95 * math.sin(step / 6) - 70 * math.tanh((step - 23) / 3)
    )


def inventory(regime, step, position):
    return 135_000 + 5_000 * position + REGIME_SCALE[regime] * (
        28 * math.sin(step / 7 + position) + 35 * math.tanh((step - 16) / 2.5)
    )


def active(events, step, kind, place):
    return next(
        (event for event in events if event["kind"] == kind and event["place"] == place
         and event["from"] <= step <= event["through"]),
        None,
    )


def simulate(case, cadence_ms, bounds):
    rng = random.Random(case["seed"])
    period = cadence_ms / 1000
    regime = case["regime"]
    events = case["events"]
    slots = []

    for step in range(case["samples"]):
        def measured(value, bound):
            return {"value": value + rng.uniform(-0.75 * bound, 0.75 * bound), "bound": bound}

        pressure_pair = {}
        for place in ("pressure_a", "pressure_b"):
            drift = active(events, step, "instrument_drift", place)
            offset = drift["magnitude"] * (step - drift["from"] + 1) if drift else 0
            pressure_pair[place] = None if active(events, step, "unavailable", place) else measured(
                pressure(regime, step) + offset, bounds["pressure_pa"]
            )

        # A prescribed upstream delivery enters the three successive synthetic control volumes.
        # Each volume withdraws its storage increment and any configured additional mass.
        upstream = 11 + REGIME_SCALE[regime] * (
            0.7 * math.sin(step / 4) + 0.55 * math.tanh((step - 22) / 2)
        )
        sections = {}
        for position, name in enumerate(SECTIONS):
            stock = inventory(regime, step, position)
            increment = stock - inventory(regime, step - 1, position)
            event = active(events, step, "simulated_loss", name)
            extra_withdrawal = event["magnitude"] if event else 0
            downstream = (upstream * period - increment - extra_withdrawal * period) / period
            sampled = {
                "inflow_kg_s": measured(upstream, bounds["flow_kg_s"]),
                "outflow_kg_s": measured(downstream, bounds["flow_kg_s"]),
                "linepack_kg": measured(stock, bounds["linepack_kg"]),
            }
            sections[name] = None if active(events, step, "unavailable", name) else sampled
            upstream = downstream

        # The archived nominal reference is issued one step before its target.
        cycle = None if active(events, step, "unavailable", "cycle") else {
            "issued_utc_ms": (step - 1) * cadence_ms,
            "outlet_pressure_pa_abs": pressure(regime, step) + rng.uniform(-15, 15),
        }
        slots.append({"utc_ms": step * cadence_ms, "cycle": cycle, "sections": sections,
                      **pressure_pair})
    return {"id": case["id"], "frames": slots}


def annotated(case, cadence_ms):
    return {
        "id": case["id"], "regime": case["regime"], "normal_only": not case["events"],
        "events": [{
            "kind": item["kind"], "place": item["place"],
            "start_utc_ms": item["from"] * cadence_ms,
            "end_utc_ms": item["through"] * cadence_ms,
        } for item in case["events"]],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("protocol", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    protocol = json.loads(args.protocol.read_text(encoding="utf-8"))
    if protocol["schema_version"] != "gazflow-incidents-protocol/v1":
        raise ValueError("version de protocole incompatible")
    args.destination.mkdir(parents=True, exist_ok=False)
    cadence = protocol["thresholds"]["cadence_ms"]
    manifest = {"protocol_sha256": digest(args.protocol), "files": {}}
    seen_ids, seen_seeds = set(), set()
    for split, cases in protocol["scenarios"].items():
        for case in cases:
            if case["id"] in seen_ids or case["seed"] in seen_seeds:
                raise ValueError("scénario ou graine réutilisés")
            if any(not (0 < event["from"] <= event["through"] < case["samples"])
                   for event in case["events"]):
                raise ValueError("annotations hors des créneaux")
            seen_ids.add(case["id"])
            seen_seeds.add(case["seed"])
        observations = {"schema_version": "gazflow-incidents-observations/v1",
                        "runs": [simulate(case, cadence, protocol["measurement_bounds"])
                                 for case in cases]}
        truth = {"schema_version": "gazflow-incidents-truth/v1",
                 "runs": [annotated(case, cadence) for case in cases]}
        for role, data in [("observations", observations), ("truth", truth)]:
            path = args.destination / f"{split}-{role}.json"
            encode(path, data)
            manifest["files"][path.name] = digest(path)
    encode(args.destination / "thresholds.json", protocol["thresholds"])
    manifest["files"]["thresholds.json"] = digest(args.destination / "thresholds.json")
    encode(args.destination / "manifest.json", manifest)


if __name__ == "__main__":
    main()
