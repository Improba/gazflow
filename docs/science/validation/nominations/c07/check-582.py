#!/usr/bin/env python3
"""Independent XML and conservation checks for one GasLib-582 fixed-command witness."""
import argparse
import copy
import hashlib
import json
import math
from pathlib import Path
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
MASS = 1e-6
PA = 1.0
DENSITY = 0.82
FILE = "GasLib-582-v2-20211129"
HASHES = {
    FILE + ".net": "f76ba873f7e1ef9ece34aed6b70ca619eb7e7b5f39ea9c29236dfd99544f5bf3",
    FILE + ".cs": "cbeba2ec201f00839c2653e4ec8e43b2fb37793f1eabc356dd68f21f5cdf98df",
    FILE + ".cdf": "0f46c55da225dabf363b9faea9b481fff1b2d6deaac12672f7ea836722b3d9ca",
    "Nominations-582-v2-20211129/nomination_cold_3104.scn":
        "73d1239cc789792e2f739667647d15a0c687c17a508977b1664b46cb45a9e1d6",
}


def require(condition, label):
    if not condition:
        raise ValueError(label)


def value(element, name):
    return float(element.find("{*}" + name).get("value"))


def check_flow(element, q):
    scale = DENSITY / 3.6
    require(value(element, "flowMin") * scale - MASS <= q <= value(element, "flowMax") * scale + MASS,
            f"flow bounds {element.get('id')}")


def signed_nomination(node, pressure):
    name = node.get("id")
    rates = {float(flow.get("value")) for flow in node.findall("{*}flow")}
    require(len(rates) == 1, f"expected fixed rate {name}")
    for bound in node.findall("{*}pressure") + node.findall("{*}contractPressureMax"):
        absolute = float(bound.get("value")) * 1e5 + (101325.0 if bound.get("unit") == "barg" else 0)
        margin = pressure - absolute if bound.get("bound") == "lower" else absolute - pressure
        require(margin >= -PA, f"nominated pressure {name}")
    return rates.pop() * DENSITY / 3.6 * (1 if node.get("type") == "entry" else -1)


def check_device(edge, controls, q, p1, p2):
    key = edge.get("id")
    # Also check both port ratings on closed equipment.
    require(p1 >= value(edge, "pressureInMin") * 1e5 - PA, f"inlet pressure {key}")
    require(p2 <= value(edge, "pressureOutMax") * 1e5 + PA, f"outlet pressure {key}")
    if key in controls["stations"]:
        require(controls["stations"][key] == {"command": "stopped"} and q == 0, f"station {key}")
        return
    command = controls["regulation"][key]
    if command["command"] == "forced_closed":
        require(q == 0, f"closed regulator {key}")
    elif command["command"] == "forced_bypass":
        require(edge.get("internalBypassRequired") == "1" and abs(p2 - p1) <= PA, f"bypass {key}")
    else:
        require(command["command"] == "in_service" and q >= -MASS, f"regulator {key}")
        available = p1 - 1e5 * (value(edge, "pressureLossIn") + value(edge, "pressureLossOut"))
        target = min(command["pressure_setpoint_pa_abs"], available)
        reduction = available - p2
        require(value(edge, "pressureDifferentialMin") * 1e5 - PA <= reduction
                <= value(edge, "pressureDifferentialMax") * 1e5 + PA, f"pressure reduction {key}")
        require(abs(p2 - target) <= PA if q > MASS else p2 >= target - PA, f"setpoint {key}")


def check(result, data):
    for name, digest in HASHES.items():
        require(hashlib.sha256((data / name).read_bytes()).hexdigest() == digest, f"SHA-256 {name}")
    network = ET.parse(data / (FILE + ".net")).getroot()
    nodes = {e.get("id"): e for e in network.find("{*}nodes")}
    arcs = {e.get("id"): e for e in network.find("{*}connections")}
    scenario = ET.parse(data / next(key for key in HASHES if key.endswith(".scn"))).getroot()[0]
    cdf = ET.parse(data / (FILE + ".cdf")).getroot()
    report = result["report"]
    outcome = report["outcome"]
    require(outcome["verdict"] == "feasible", "independent replay failed")
    require(result["nomination"] == scenario.get("id"), "different scenario")
    evidence = outcome["evidence"]
    replay = evidence["replay"]
    stamp = replay["model_stamp"]
    require(replay["status"] == "converged" and stamp["eos_evaluation"] == "direct", "direct replay")
    require(stamp["model_options"]["eos"] == "gerg2008"
            and stamp["model_options"]["friction"] == "colebrook_white", "model")
    require(report["optimizer"]["tolerance"] == {
        "mass_kg_s": MASS, "pressure_pa": PA, "replay_relative": 1e-6}, "tolerances")
    require(evidence["fuel"]["station_fuel_kg_s"] == 0 and evidence["fuel"]["allowance"] == "fixed",
            "unexpected fuel")
    require(len(evidence["margins"]) == 5474 and all(
        math.isfinite(row["value_si"]) and row["value_si"] >= -row["tolerance_si"]
        for row in evidence["margins"]), "replay margin")
    require(report["examined"] == 76 and not report["discovery_truncated"]
            and report["nonlinear_attempts"] == 1 and report["untested_ranked_configurations"] == 8,
            "discrete search coverage")
    controls = evidence["controls"]
    recipe = json.loads((HERE / "cold-3104.json").read_text())
    commands = json.loads((HERE / "cold-3104-commands.json").read_text())["conditions"]
    require(controls["pressure_pa_abs"] == {recipe["anchor"]: recipe["initial_pressure_pa_abs"]},
            "pressure reference")
    choices = report["verified_choices"]
    require(choices == {"dG_1": "d1", "dG_2": "d1_3"}, "decisions")
    require([a["choices"] for a in report["attempts"] if a["verified"]] == [choices], "journal")
    settings = {e.get("id"): e for group in cdf for decision in group
                if choices[group.get("id")] == decision.get("id") for e in decision}
    closed = {k for k, s in settings.items() if s.get("value") == "0"}
    require(set(controls["closed_elements"]) == {k for k in closed if k.startswith("valve_")}, "valves")
    expected = commands["regulation"].copy()
    for key in closed:
        if key.startswith("controlValve_"):
            expected[key] = {"command": "forced_closed"}
    require(controls["regulation"] == expected, "regulator settings")
    values = replay["values"]
    require(values["closure"]["temperature_k"] == 288.15, "temperature")
    p = values["pressure_pa_abs"].copy()
    flows = values["mass_flow_kg_s"].copy()
    idle = {k for zone in evidence["out_of_service"] for k in zone}
    require(len(p) == 568 and len(flows) == 586 and len(idle) == 14, "scope")
    require(set(p).isdisjoint(idle) and set(p) | idle == nodes.keys(), "node coverage")
    # No simulation or measurement on these disconnected components. Construct an
    # independent constant-pressure equilibrium and reject any incompatible edge.
    p.update(dict.fromkeys(idle, 5e6))
    require(p[recipe["anchor"]] == recipe["initial_pressure_pa_abs"], "anchor")
    rates = {node.get("id"): signed_nomination(node, p[node.get("id")])
             for node in scenario.findall("{*}node")}
    require(len(rates) == 160 and rates.keys() & idle == {"sink_21"} and rates["sink_21"] == 0,
            "off-service demand")
    require(rates.keys() - idle == evidence["boundaries"].keys(), "missing boundary")
    for key, row in evidence["boundaries"].items():
        require(abs(row["delivered_injection_kg_s"] - rates[key]) <= MASS, f"delivery {key}")
        require(row["pressure_pa_abs"] == p[key], f"recorded pressure {key}")
    require(controls["mass_injection_kg_s"].keys() == rates.keys() - {recipe["anchor"]},
            "nominated commands")
    for key, q in controls["mass_injection_kg_s"].items():
        require(abs(rates[key] - q) <= MASS, f"nominated command {key}")
    residual = {key: -rates.get(key, 0.) for key in nodes}
    for key, node in nodes.items():
        require(value(node, "pressureMin") * 1e5 - PA <= p[key] <= value(node, "pressureMax") * 1e5 + PA,
                f"node pressure {key}")
        if node.tag.endswith("source"):
            require(value(node, "normDensity") == DENSITY, f"density {key}")
        if key in rates:
            check_flow(node, rates[key] if node.tag.endswith("source") else -rates[key])
    for key, edge in arcs.items():
        a, b = edge.get("from"), edge.get("to")
        kind = edge.tag.split("}")[-1]
        if a in idle or b in idle:
            require(key not in flows, f"unexpected idle flow {key}")
            if key not in closed:
                require(kind == "shortPipe" and a in idle and b in idle
                        and value(nodes[a], "height") == value(nodes[b], "height"),
                        f"unproven idle connection {key}")
            flows[key] = 0.0
        q = flows[key]
        check_flow(edge, q)
        residual[a] += q
        residual[b] -= q
        if key in closed:
            require(q == 0., f"closed connection {key}")
        if key in settings and (direction := settings[key].get("flowDirection")):
            require((q if direction == "0" else -q) >= -MASS, f"direction {key}")
        if kind == "valve":
            require(abs(p[a] - p[b]) <= value(edge, "pressureDifferentialMax") * 1e5 + PA, key)
        if kind == "shortPipe" or (kind == "valve" and key not in closed):
            require(abs(p[a] - p[b]) <= PA, f"lossless connection {key}")
        if kind == "pipe":
            inside = values["pipe_internal_pressure_pa_abs"].get(key, [])
            require(max(p[a], p[b], *inside) <= value(edge, "pressureMax") * 1e5 + PA, f"pipe {key}")
        if kind == "compressorStation":
            require(key in closed or commands["stations"][key]["command"] == "stopped",
                    f"station setting {key}")
        if kind in ("controlValve", "compressorStation"):
            check_device(edge, controls, q, p[a], p[b])
    require(len(p) == 582 and flows.keys() == arcs.keys() and len(flows) == 609, "coverage")
    require(all(math.isfinite(x) and abs(x) <= MASS for x in residual.values()), "node balance")
    return {"pressure_pa_abs": p, "mass_flow_kg_s": flows, "analytic_nodes": sorted(idle),
            "max_mass_residual_kg_s": max(map(abs, residual.values())),
            "max_delivery_error_kg_s": max(abs(row["delivered_injection_kg_s"] - rates[k])
                                           for k, row in evidence["boundaries"].items())}


def counterexamples(result, data):
    """Reject alterations even when the recorded verdict and replay margins are unchanged."""
    for name, bucket, key, wrong in (
        ("wrong valve direction", "mass_flow_kg_s", "valve_19", 1.0),
        ("closed connection", "mass_flow_kg_s", "valve_2", 1.0),
        ("unbalanced node", "mass_flow_kg_s", "pipe_23", 0.0),
        ("missing idle island", "pressure_pa_abs", "sink_21", 5e6),
        ("altered pressure", "pressure_pa_abs", "sink_122", 1e5),
    ):
        changed = copy.deepcopy(result)
        changed["report"]["outcome"]["evidence"]["replay"]["values"][bucket][key] = wrong
        try:
            check(changed, data)
        except ValueError:
            continue
        raise AssertionError(name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("data", type=Path)
    parser.add_argument("--full-state", type=Path)
    args = parser.parse_args()
    result = json.loads(args.report.read_text())
    state = check(result, args.data)
    counterexamples(result, args.data)
    if args.full_state:
        args.full_state.write_text(json.dumps(state, sort_keys=True, allow_nan=False) + "\n")
    print({k: v for k, v in state.items() if k.startswith("max_")})
