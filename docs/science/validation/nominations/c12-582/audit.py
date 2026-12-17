#!/usr/bin/env python3
"""C12 independent bounds, balance, service and stock audit, using C07 XML readers."""
import argparse
import copy
import hashlib
import json
import math
import runpy
import xml.etree.ElementTree as ET
from pathlib import Path

HERE = Path(__file__).resolve().parent
C07 = HERE.parent / "c07"
XML = runpy.run_path(str(C07 / "check-582.py"))
require = XML["require"]
number = XML["value"]
SHA = "184e4b4b8d2a22c09217c03c8e3d37059722add9d69deb60a1eccd3e0c12898f"
STATION = "compressorStation_5"
ANCHOR = "source_28"
MASS = 1e-6
PA = 1.0


def near(value, expected, tolerance, label):
    require(abs(value - expected) <= tolerance, f"{label} {value} vs {expected}")


def balance(total_in, total_out, fuel):
    near(total_in, total_out + fuel, MASS, "balance with fuel")


def required_rate(node, nominated, transfer):
    if transfer and node in ("source_26", "sink_128"):
        require(nominated == 0, "unexpected public rate")
        return 64.0 if node == "source_26" else -64.0
    return nominated


def limit(value, lower, upper, label):
    require(math.isfinite(value) and lower - PA <= value <= upper + PA,
            f"pressure {label} {value} outside [{lower},{upper}]")


def compare(a, b):
    near(a["delivered_kg_s"], b["delivered_kg_s"], MASS, "service")
    near(a["stock_kg"], b["stock_kg"], 1.0, "inventory")


def read_xml(data):
    protocol = (HERE / "protocol.json").read_bytes()
    require(hashlib.sha256(protocol).hexdigest() == SHA, "protocol SHA")
    manifest = json.loads(protocol)
    for name, digest in manifest["files"].items():
        require(hashlib.sha256((data / name).read_bytes()).hexdigest() == digest, name)
    commands = (C07 / "cold-3104-commands.json").read_bytes()
    require(hashlib.sha256(commands).hexdigest() == manifest["c07_commands_sha256"], "settings")
    network = ET.parse(data / (XML["FILE"] + ".net")).getroot()
    nodes = {e.get("id"): e for e in network.find("{*}nodes")}
    arcs = {e.get("id"): e for e in network.find("{*}connections")}
    scenario = ET.parse(data / next(key for key in manifest["files"] if key.endswith(".scn"))).getroot()[0]
    cdf = ET.parse(data / (XML["FILE"] + ".cdf")).getroot()
    settings = {e.get("id"): e for group in cdf for decision in group
                if decision.get("id") in manifest["reference"]["decisions"] for e in decision}
    require(len(nodes) == 582 and len(arcs) == 609 and len(settings) == 21, "inventory")
    machine = ET.parse(data / (XML["FILE"] + ".cs")).find(
        "./{*}compressorStation[@id='compressorStation_5']/{*}compressors/{*}turboCompressor[@id='compressor_1']")
    require(machine is not None, "machine missing")
    return nodes, arcs, scenario, settings, json.loads(commands)["conditions"], machine


def check_controls(row, settings, base):
    name = row["name"]
    controls = row["controls"]
    anchor = controls["pressure_pa_abs"]
    require(set(anchor) == {ANCHOR}, "pressure anchor")
    if name.startswith("transfer_b_"):
        require(8.36e6 <= anchor[ANCHOR] <= 8.42e6, "anchor adjustment")
    else:
        require(anchor[ANCHOR] == 8.39e6, "anchor value")
    closed = {k for k, s in settings.items() if s.get("value") == "0"}
    require(set(controls["closed_elements"]) == {k for k in closed if k.startswith("valve_")}, "valves")
    regulation = dict(base["regulation"])
    regulation["controlValve_2"] = {"command": "forced_closed"}
    stations = {key: {"command": "stopped"} for key in base["stations"]}
    if name != "cold_3104":
        if name == "published_demand":
            regulation["controlValve_21"] = {**regulation["controlValve_21"], "pressure_setpoint_pa_abs": 4.8e6}
            target = {"quantity": "inlet_mass_flow_kg_s", "value": 64.0}
        else:
            regulation["controlValve_21"] = {"command": "forced_closed"}
            target = {"quantity": "inlet_pressure_pa_abs", "value": 4.8e6 if name == "transfer_a" else 4.9e6}
        stations[STATION] = {"command": "in_service", "configuration_id": "config_2",
                             "setpoint": target, "ambient_temperature_k": 288.15}
    require(controls["stations"] == stations and controls["regulation"] == regulation,
            "station or regulator command")
    return closed


def verify(row, xml):
    nodes, arcs, scenario, settings, base, equipment = xml
    name = row["name"]
    active = name != "cold_3104"
    transfer = name.startswith("transfer_")
    controls = row["controls"]
    closed = check_controls(row, settings, base)
    evidence = row["verified"]
    state = evidence["state"]
    p = state["pressure_pa_abs"].copy()
    flows = state["mass_flow_kg_s"].copy()
    idle = {key for group in evidence["idle"] for key in group}
    require(len(p) == 568 and len(flows) == 586 and len(idle) == 14 and len(evidence["idle"]) == 6,
            "coverage")
    require(p.keys() | idle == nodes.keys() and flows.keys() <= arcs.keys(), "network")
    p.update(dict.fromkeys(idle, 5e6))
    near(p[ANCHOR], controls["pressure_pa_abs"][ANCHOR], PA, "anchor")
    if not active:
        near(p["sink_122"], 7871006.23, PA, "C07 control")
    margins = []
    for node in scenario.findall("{*}node"):
        key = node.get("id")
        for bound in node.findall("{*}pressure") + node.findall("{*}contractPressureMax"):
            level = float(bound.get("value")) * 1e5 + (101325.0 if bound.get("unit") == "barg" else 0)
            margins.append((p[key] - level if bound.get("bound") == "lower" else level - p[key], key))
    rates = {n.get("id"): required_rate(n.get("id"), XML["signed_nomination"](n, p[n.get("id")]), transfer)
             for n in scenario.findall("{*}node")}
    require(len(rates) == 160 and rates.keys() & idle == {"sink_21"} and rates["sink_21"] == 0,
            "boundary inventory")
    require(controls["mass_injection_kg_s"].keys() == rates.keys() - {ANCHOR}, "injection coverage")
    for key, q in controls["mass_injection_kg_s"].items():
        near(q, rates[key], MASS, key)
    account = evidence["fuel"]
    fuel = account["station_fuel_kg_s"]
    require(account["allowance"] == ("anchor_covers_fuel" if active else "fixed"), "fuel policy")
    require(fuel > 0 if active else fuel == 0, "fuel")
    rates[ANCHOR] += fuel
    require(rates.keys() - idle == evidence["boundaries"].keys(), "missing boundary")
    for key, boundary in evidence["boundaries"].items():
        near(boundary["delivered_injection_kg_s"], rates[key], MASS, key)
        near(boundary["pressure_pa_abs"], p[key], PA, key)
    actual = [r["delivered_injection_kg_s"] for r in evidence["boundaries"].values()]
    delivered = -math.fsum(q for q in actual if q < 0)
    near(delivered, 381.40867278 + (64.0 if transfer else 0), MASS, "delivery")
    balance(math.fsum(q for q in actual if q > 0), delivered, fuel)
    residual = {key: -rates.get(key, 0.) for key in nodes}
    for key, node in nodes.items():
        limit(p[key], number(node, "pressureMin") * 1e5, number(node, "pressureMax") * 1e5, key)
        if key in rates:
            XML["check_flow"](node, rates[key] if node.tag.endswith("source") else -rates[key])
    stock = 0.0
    pipes = set()
    for key, edge in arcs.items():
        a, b = edge.get("from"), edge.get("to")
        kind = edge.tag.split("}")[-1]
        if a in idle or b in idle:
            require(key not in flows, f"unexpected idle flow {key}")
            require(key in closed or (kind == "shortPipe" and a in idle and b in idle
                    and number(nodes[a], "height") == number(nodes[b], "height")), f"unproven island {key}")
            flows[key] = 0.0
        q = flows[key]
        XML["check_flow"](edge, q)
        residual[a] += q
        residual[b] -= q - (fuel if key == STATION else 0)
        if key in closed:
            require(q == 0., f"closed {key}")
        if key in settings and (direction := settings[key].get("flowDirection")):
            require((q if direction == "0" else -q) >= -MASS, f"direction {key}")
        if kind == "valve":
            require(abs(p[a] - p[b]) <= number(edge, "pressureDifferentialMax") * 1e5 + PA, key)
        if kind == "shortPipe" or (kind == "valve" and key not in closed):
            near(p[a], p[b], PA, key)
        if kind == "pipe":
            pipes.add(key)
            limit(max(p[a], p[b]), 0, number(edge, "pressureMax") * 1e5, key)
            cell, = state["pipe_cells"][key]
            density = cell["density_kg_m3"]
            require(math.isfinite(density) and density > 0, key)
            stock += density * math.pi * (number(edge, "diameter") / 2000)**2 * number(edge, "length") * 1000
        if key == STATION and active:
            limit(p[a], number(edge, "pressureInMin") * 1e5, math.inf, key)
            limit(p[b], 0, number(edge, "pressureOutMax") * 1e5, key)
            require(p[b] > p[a], "pressure gain")
            near(q, 64.0, MASS, "inlet flow")
            if transfer:
                near(p[a], controls["stations"][STATION]["setpoint"]["value"], PA, "suction")
        elif kind in ("controlValve", "compressorStation"):
            XML["check_device"](edge, controls, q, p[a], p[b])
    require(len(pipes) == 278 and pipes == state["pipe_cells"].keys(), "pipes")
    near(stock, state["stock_kg"], 1e-6, "recomputed stock")
    require(all(abs(x) <= MASS for x in residual.values()), "node balance")
    result = {"name": name, "status": "verified", "delivered_kg_s": delivered,
              "min_nominated_pressure_margin_pa": min(margins)[0],
              "min_nominated_pressure_node": min(margins)[1],
              "stock_kg": stock, "fuel_kg_s": fuel, "anchor_pa": p[ANCHOR],
              "max_balance_kg_s": max(map(abs, residual.values())),
              "sink_122_pa": p["sink_122"], "margin_count": evidence["margin_count"],
              "elapsed_s": row["elapsed_s"], "scaled_residual": state["report"]["scaled_residual"],
              "warnings": state["warnings"]}
    if active:
        station = state["station"]
        machine, = station["machines"]
        drive, = station["drives"]
        require(station["mode"] == "compression" and not station["violated_limits"]
                and station["configuration_id"] == "config_2" and machine["machine_id"] == "compressor_1"
                and machine["head_j_kg"] > 0 and drive["input_power_w"] > 0
                and drive["shaft_power_w"] > 0, "machine")
        near(station["m_in_kg_s"], flows[STATION], MASS, "compression inlet")
        balance(station["m_in_kg_s"], station["m_out_kg_s"], fuel)
        near(drive["fuel_kg_s"], fuel, MASS, "fuel")
        near(machine["mass_flow_kg_s"], station["m_out_kg_s"], MASS, "machine flow")
        require(number(equipment, "speedMin") <= 60*machine["speed_per_s"] <= number(equipment, "speedMax")
                and drive["drive_id"] == equipment.get("drive")
                and drive["maximum_shaft_power_w"] >= drive["shaft_power_w"], "machine limits")
        near(drive["input_power_w"]/drive["net_calorific_value_j_kg"], fuel, MASS, "energy balance")
        result.update(suction_pa=p["innode_401"], discharge_pa=p["innode_402"],
                      shaft_w=drive["shaft_power_w"], input_w=drive["input_power_w"],
                      speed_per_s=machine["speed_per_s"], outlet_kg_s=station["m_out_kg_s"])
    return result


def matching_schedule(results, matched):
    """Check all anchor choices and ensure a rejected trial cannot be silently skipped."""
    a = results[2]
    attempts = results[3:]
    expected = 8.39e6
    previous = None
    for index, trial in enumerate(attempts):
        if trial["status"] != "verified" or a["status"] != "verified":
            require(index == len(attempts)-1 and matched is None, "ignored rejection")
            return False
        current = trial["anchor_pa"]
        near(current, expected, PA, "anchor schedule")
        gap = trial["stock_kg"] - a["stock_kg"]
        if abs(gap) <= 1.0:
            require(index == matched == len(attempts)-1, "matched index")
            compare(a, trial)
            return True
        if previous is None:
            expected = 8.38e6
        else:
            last, last_gap = previous
            if gap == last_gap:
                require(index == len(attempts)-1 and matched is None, "unstable secant")
                return False
            predicted = current - gap * (current - last) / (gap - last_gap)
            expected = min(8.42e6, max(8.36e6, predicted))
        previous = current, gap
    require(matched is None, "false stock match")
    return False


def counterexamples(lines, xml):
    """Alter real copies without altering the solver's verdict or cached margin count."""
    tests = [("pressure", ("verified", "state", "pressure_pa_abs", "sink_122"), 1e5),
             ("withheld fuel", ("verified", "fuel", "station_fuel_kg_s"), 0.0),
             ("machine", ("verified", "state", "station", "machines", 0, "speed_per_s"), 0.0),
             ("flow", ("verified", "state", "mass_flow_kg_s", "pipe_243"), 0.0),
             ("service", ("verified", "boundaries", "sink_128", "delivered_injection_kg_s"), 0.0),
             ("stock", ("verified", "state", "stock_kg"), 0.0)]
    for label, path, value in tests:
        copy_row = copy.deepcopy(lines[2])
        current = copy_row
        for key in path[:-1]:
            current = current[key]
        current[path[-1]] = value
        try:
            verify(copy_row, xml)
        except ValueError:
            continue
        raise AssertionError(f"false positive on {label}")
    return [label for label, _, _ in tests]


def audit(path, data):
    xml = read_xml(data)
    lines = [json.loads(line) for line in path.read_text().splitlines()]
    require(len(lines) >= 5 and all(r["protocol_sha256"] == SHA for r in lines), "incomplete transcript")
    end = lines.pop()
    require(end["status"] == "finished" and 4 <= len(lines) <= 9, "run budget")
    names = ["cold_3104", "published_demand", "transfer_a"]
    names.extend(f"transfer_b_{i}" for i in range(len(lines)-3))
    require([r["name"] for r in lines] == names, "run order")
    results = []
    for row in lines:
        stamp = row["stamp"]
        require(stamp["eos_evaluation"] == "direct" and stamp["model_options"]["eos"] == "gerg2008"
                and stamp["model_options"]["friction"] == "colebrook_white", "hydraulic model")
        require(row["tolerance"] == {"mass_kg_s": MASS, "pressure_pa": PA, "replay_relative": 1e-6},
                "NoVa tolerances")
        check_controls(row, xml[3], xml[4])
        if row["status"] == "rejected":
            why = row.get("rejection") or row.get("solver_error") or row.get("reason")
            require(why, "missing refusal")
            results.append({"name": row["name"], "status": "rejected", "reason": why,
                            "elapsed_s": row["elapsed_s"]})
            continue
        require(row["status"] == "replayed", "unknown verdict")
        try:
            results.append(verify(row, xml))
        except ValueError as error:
            results.append({"name": row["name"], "status": "audit_rejected", "reason": str(error)})
    # A mismatch with the independent audit is itself a failure, reported with its reason.
    comparable = (results[0]["status"] == "verified"
                  and not any(r["status"] == "audit_rejected" for r in results)
                  and matching_schedule(results, end["matched_b_index"]))
    return {"protocol_sha256": SHA, "replays": results, "comparable": comparable,
            "rejected_mutations": counterexamples(lines, xml) if comparable else [],
            "elapsed_s": end["elapsed_s"], "peak_kib": end["peak_kib"]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jsonl", type=Path)
    parser.add_argument("data", type=Path)
    args = parser.parse_args()
    verdict = audit(args.jsonl, args.data)
    print(json.dumps(verdict, ensure_ascii=False, indent=2, allow_nan=False))
    raise SystemExit(0 if verdict["comparable"] else 1)
