"""Audit R09 du seul témoin C06 et de ses trois dérivés à service constant."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re

FIXTURE = Path(__file__).resolve().parents[1] / "c06" / "cas-r09.json"
SHA = "d4600137c1148a417739d0904ff824deffd7d17510ed5950ec95519edb99fcfe"
ADD = {"gaz-bas": 0.02, "gaz-haut": 0.03, "injection-fixe": 0.02}
MASS, PRESSURE = 1e-8, 0.01
CP, TEMP, MOLAR = 2200.0, 288.0, 16.04246
R = 8.31446261815324 / (MOLAR / 1000)
LHV = 50e6
REJECTION = "candidate differs from its replay or violates operating limits"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def unique(pairs):
    result = dict(pairs)
    require(len(pairs) == len(result), "clé JSON répétée")
    return result


def finite(token):
    number = float(token)
    require(math.isfinite(number), f"valeur non finie {token}")
    return number


def load(raw):
    return json.loads(raw, object_pairs_hook=unique, parse_constant=finite, parse_float=finite)


def fixture():
    raw = FIXTURE.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == SHA, "entrée C06 différente")
    return load(raw)


def delivery(pb, q, pipe):
    """Pression terminale en Pa absolus, conduite lisse isotherme du témoin."""
    diameter = pipe["diameter_m"]
    area = math.pi * diameter**2 / 4
    factor = pipe["length_m"] / diameter * (q / area)**2 * R * TEMP
    t = TEMP * 1.8
    k = (9.379 + 0.01607 * MOLAR) * t**1.5 / (209.2 + 19.26 * MOLAR + t)
    x = 3.448 + 986.4 / t + 0.01009 * MOLAR
    low, high = pb / 2, pb
    for _ in range(60):
        pc = (low + high) / 2
        rho = 2 * (pb**2 + pb*pc + pc**2) / (3 * (pb + pc) * R * TEMP)
        mu = 1e-7 * k * math.exp(x * (rho / 1000)**(2.447 - 0.2224 * x))
        reynolds = q * diameter / (area * mu)
        y = 10
        for _ in range(15):
            y = 2 * math.log10(reynolds / (2.51 * y))
        if pb**2 - pc**2 > factor / y**2:
            low = pc
        else:
            high = pc
    return (low + high) / 2


def reference(src, name, machine):
    """Dérive les attendus de la seule entrée C06 et du protocole publié."""
    case = src["cases"].get(name, src["cases"]["nominal"])
    pa, q = src["source_pressure_pa_abs"], src["demand_kg_s"]
    station, pipe = src["network"]["edges"]
    unit = next(c for c in station["equipment"]["compressors"] if c["id"] == machine)
    eta = unit["adiabatic_efficiency"]
    head = CP * TEMP * ((src["station_outlet_target_pa_abs"] / pa)**(R / CP) - 1)
    maximum = case.get("machine_max_power_w", {}).get(machine, 5e6)
    shaft = min(maximum, q * head / eta)
    pb = pa * (1 + eta * shaft / (q * CP * TEMP))**(CP / R)
    pc = delivery(pb, q, pipe)
    gas = name in ADD and machine == "economique"
    allowance = "anchor_covers_fuel" if name in ("gaz-bas", "gaz-haut") else "fixed"
    fuel = 2 * shaft / LHV if gas else 0
    demand = q + fuel
    boundaries = {}
    for node, pressure, rate, actual in (("a", pa, q, demand), ("c", pc, -q, -q)):
        boundaries[node] = dict(pressure_pa_abs=pressure, pressure_anchor=node == "a",
                                delivered_injection_kg_s=actual,
                                nominated_injection_kg_s=dict(min=rate, max=rate))
    margin = pc - case["min_exit_pressure_pa_abs"]
    violations = []
    if margin < -PRESSURE:
        violations.append(dict(object="c", quantity="nominated_pressure", unit="Pa",
                               side="min", value_si=margin, tolerance_si=PRESSURE))
    if allowance == "fixed" and fuel > MASS:
        violations.append(dict(object="a", quantity="nominated_injection", unit="kg/s",
                               side="max", value_si=-fuel, tolerance_si=MASS))
    if violations:
        point = dict(status="rejected_point", boundaries=boundaries, modes=[], violations=violations)
        return point, None
    drive = dict(drive_id=unit["drive_id"], shaft_power_w=shaft, maximum_shaft_power_w=maximum,
                 input_power_w=2*shaft if gas else shaft, electrical_input_w=0 if gas else shaft,
                 fuel_kg_s=fuel, net_calorific_value_j_kg=LHV if gas else None)
    compressor = dict(machine_id=machine, inlet_pressure_pa_abs=pa, outlet_pressure_pa_abs=pb,
                      mass_flow_kg_s=q, head_j_kg=head, shaft_power_w=shaft, adiabatic_efficiency=eta)
    station = dict(mode="compression", configuration_id=machine, active_equation="setpoint",
                   violated_limits=[], machines=[compressor], drives=[drive], m_in_kg_s=demand,
                   m_out_kg_s=q, fuel_kg_s=fuel, fuel_node_id=None, recycle_kg_s=0)
    account = dict(allowance=allowance, station_fuel_kg_s=fuel, anchor_nominated_kg_s=q,
                   anchor_delivered_kg_s=demand, anchor_excess_kg_s=fuel, anchor_excess_relative=fuel/q)
    point = dict(status="verified", boundaries=boundaries, pressure_pa_abs=dict(a=pa, b=pb, c=pc),
                 pipe_kg_s=q, station=station, fuel=account)
    price = ADD.get(name, 0) * 2 if gas else (0.05 if name in ADD else 0)
    return point, src["choices"][machine]["fixed_cost"] + shaft * price / 1000


def check(got, expected, path, absolute=None):
    """Compare les champs physiques requis sans ignorer une deuxième machine ou limite."""
    if isinstance(expected, dict):
        require(isinstance(got, dict) and got.keys() >= expected.keys(), f"{path} incomplet")
        if path.endswith((".boundaries", ".pressure_pa_abs", ".choices")):
            require(got.keys() == expected.keys(), f"{path} identifiants")
        for key, value in expected.items():
            tolerance = absolute
            if key.endswith("pressure_pa_abs"):
                tolerance = PRESSURE
            if key.endswith("_kg_s"):
                tolerance = MASS
            if key == "value_si":
                tolerance = PRESSURE if expected["unit"] == "Pa" else MASS
            check(got[key], value, f"{path}.{key}", tolerance)
    elif isinstance(expected, list):
        require(isinstance(got, list) and len(got) == len(expected), f"{path} cardinal")
        for i, item in enumerate(expected):
            check(got[i], item, f"{path}[{i}]", absolute)
    elif type(expected) in (float, int):
        delta = absolute if absolute is not None else abs(expected) * 1e-8
        if path.endswith((".tolerance_si", ".examined", ".fuel_per_kwh", ".electricity_per_kwh")) or ".tolerance." in path:
            delta = 0
        require(type(got) in (int, float) and abs(got - expected) <= delta,
                f"{path} = {got!r}, attendu {expected!r} ± {delta}")
    else:
        require(type(got) is type(expected) and got == expected, f"{path} = {got!r}, attendu {expected!r}")


def audit(report):
    src = fixture()
    check(report, dict(schema="gazflow-r09-cost/v1", fixture_sha256=SHA), "dossier")
    names = [*src["cases"], *ADD]
    require([r["case"] for r in report["cases"]] == names, "ordre ou couverture des scénarios")
    digests, decisions = set(), []
    for row in report["cases"]:
        name = row["case"]
        digest = row["problem_sha256"]
        require(re.fullmatch("[0-9a-f]{64}", digest) and digest not in digests, f"{name} empreinte")
        digests.add(digest)
        case = src["cases"].get(name, src["cases"]["nominal"])
        domain = set(src["choices"]) - set(case["unavailable"])
        check(row, dict(examined=len(domain), remaining=False, empty=not domain,
                        allowance="anchor_covers_fuel" if name in ("gaz-bas", "gaz-haut") else "fixed",
                        objective=dict(kind="cost", electricity_per_kwh=0.05 if name in ADD else 0,
                                       fuel_per_kwh=ADD.get(name, 0)),
                        tolerance=dict(mass_kg_s=MASS, pressure_pa=PRESSURE, replay_relative=1e-6)), name)
        attempts = {a["choices"]["machine"]: a for a in row["attempts"]}
        points = {p["choice"]: p["point"] for p in row["points"]}
        require(domain == points.keys() == attempts.keys() and
                len(domain) == len(row["attempts"]) == len(row["points"]), f"{name} couverture")
        prices, alternatives = {}, {}
        for machine in sorted(domain):
            path = f"{name}.{machine}"
            expected, cost = reference(src, name, machine)
            point = points[machine]
            check(point, expected, path)
            check(attempts[machine], dict(choices=dict(machine=machine), origin="enumeration",
                  status="verified" if cost is not None else "not_found",
                  objective_value=cost, reason=None if cost is not None else REJECTION), path)
            a, c = (point["boundaries"][node] for node in "ac")
            detail = dict(supply_kg_s=a["delivered_injection_kg_s"], delivery_kg_s=-c["delivered_injection_kg_s"],
                          delivery_margin_pa=c["pressure_pa_abs"] - case["min_exit_pressure_pa_abs"],
                          cost_per_hour=attempts[machine]["objective_value"])
            if cost is None:
                detail["refused"] = point["violations"]
            else:
                require("violations" not in point and "simplified_point" not in point["station"], path)
                check(a["delivered_injection_kg_s"] + c["delivered_injection_kg_s"],
                      point["station"]["fuel_kg_s"], path + ".balance", MASS)
                prices[machine] = cost
                detail["fuel_kg_s"] = point["station"]["fuel_kg_s"]
                detail["variable_per_hour"] = detail["cost_per_hour"] - src["choices"][machine]["fixed_cost"]
            alternatives[machine] = detail
        winner = min(prices, key=prices.get) if prices else None
        if winner:
            check(row["best"], dict(choice=winner, cost=prices[winner]), name + ".best")
            for key in ("boundaries", "station", "fuel"):
                require(row["best"][key] == points[winner][key], f"{name} rejeu différent pour {key}")
        else:
            require(row["best"] is None, f"{name} choix sans point vérifié")
        decisions.append(dict(case=name, problem_sha256=digest, best=winner, alternatives=alternatives))
    return dict(schema="gazflow-r09-cost-audit/v1", fixture_sha256=SHA, decisions=decisions)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    try:
        raw = parser.parse_args().report.read_bytes()
        print(json.dumps(dict(report_sha256=hashlib.sha256(raw).hexdigest(), **audit(load(raw))),
                         indent=2, allow_nan=False))
    except (ValueError, KeyError, TypeError, ArithmeticError, OSError) as exc:
        parser.exit(1, f"R09 refusé, {exc}\n")
