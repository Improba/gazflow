"""Frozen C11 study, purchase menus after 60 s and independent cash and mass checks."""
from hashlib import sha256
import json
import math
import re

# Terminal source A flow, final purchase tariff, admissible schedule discrepancy.
VARIANTS = {
    "reference": (.20, 4, 1),
    "ramp-a": (.15, 4, 1),
    "ramp-b": (.25, 4, 1),
    "interactive-a": (.30, 4, 1),
    "tariff-a": (.20, 5, 1),
    "tariff-b": (.20, 6, 1),
    "interactive-b": (.25, 5, 1),
    "strict": (.20, 4, .1),
}
OPENING = (.25**2 * 2000 + .125**2 * 500) * math.pi * (5e6 / 150000)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def encode(value):
    return json.dumps(value, allow_nan=False, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return sha256(encode(value)).hexdigest()


def case(name):
    terminal, price, gap = VARIANTS[name]
    network = {
        "nodes": [{"id": key, "kind": "exit" if key == "d" else "entry", "elevation_m": 0,
                   "pressure_bounds_pa_abs": {"min": 4.9e6, "max": 5.1e6}} for key in "abd"],
        "edges": [
            {"id": "trunk", "kind": "pipe", "from": "a", "to": "d", "length_m": 2000,
             "diameter_m": .5, "roughness_m": 1e-5, "mass_flow_bounds_kg_s": {"min": -10, "max": 10}},
            {"id": "backup_valve", "kind": "valve", "from": "b", "to": "a"},
            {"id": "backup_pipe", "kind": "pipe", "from": "b", "to": "a", "length_m": 500,
             "diameter_m": .25, "roughness_m": 1e-5},
        ],
    }
    template = {
        "model_options": {"eos": "ideal_gas"},
        "solver_options": {"integrator": "tr_bdf2", "step_control": {"adaptive": False, "max_seconds": 10}},
        "closure": {"temperature_k": 300, "mole_fractions": {"CH4": 1.0}, "max_cell_length_m": 1000,
                    "eos": {"model": "ideal_gas", "cp_j_kg_k": 2200, "specific_gas_constant_j_kg_k": 500}},
        "duration_s": 180, "boundary_profiles": {},
        "initial": {"method": "supplied", "pressure_pa_abs": dict.fromkeys("abd", 5e6),
                    "conditions": {"mass_injection_kg_s": {"a": 1, "b": 1, "d": -2}},
                    "pipe_profiles": {
                        key: [{"position_m": x, "pressure_pa_abs": 5e6, "mass_flow_kg_s": rate}
                              for x in mesh]
                        for key, mesh, rate in [("trunk", [0, 1000, 2000], 2), ("backup_pipe", [0, 500], 0)]}},
    }
    periods = []
    for index, (caps, tariffs, choices) in enumerate([
        ([4, 2], [2, 3], [[1, 1], [3, 0]]),
        ([4, 2], [1, 2], [[2, 0], [3, 0], [1, 1], [4, 0]]),
        ([4, 0], [price, 2], [[2.1, 0], [terminal, 0], [1, .1]]),
    ]):
        periods.append({
            "seconds": 60, "delivery_kg_s": {"d": 2},
            "offers": [{"maximum_kg_s": cap, "eur_per_kg": cost} for cap, cost in zip(caps, tariffs)],
            "choices": [{"source_kg_s": rates, "estimated_fuel_kg_s": 0, "estimated_electricity_w": 0}
                        for rates in choices],
            "locked_choice": 0 if index == 0 else None,
            "unavailable_elements": ["backup_valve"] if index == 2 else [],
            "electricity_eur_per_mwh": 50, "operating_cost_eur": 3 * (index + 1),
        })
    dispatch = {"opening_stock_kg": OPENING, "transition": "linear",
                "operating_stock_kg": {"min_kg": OPENING - 15, "max_kg": OPENING + 100},
                "terminal_stock_kg": {"min_kg": OPENING, "max_kg": OPENING + 15},
                "sources": [{"node_id": key, "initial_kg_s": 1, "ramp_kg_s_per_s": .048} for key in "ab"],
                "periods": periods}
    return {"network": network, "template": template, "dispatch": dispatch,
            "budget": {"transitions": 32, "candidates": 1},
            "limits": {"pressure_pa": 1e-3, "mass_flow_kg_s": 1e-8, "mass_balance_kg": 1e-6,
                       "scheduled_mass_difference_kg": gap}}


def audit(name, result):
    terminal, price, tolerance = VARIANTS[name]
    expected = case(name)
    require(result["frozen_until_s"] == 60 and result["budget"] == expected["budget"]
            and result["limits"] == expected["limits"], "Changed replay settings")
    account = {}
    prefixes = set()
    for arm in ("reference", "cost_guided"):
        guided = arm == "cost_guided"
        rejected = guided and name == "strict"
        run = result[arm]
        attempt, = run["attempts"]
        proof = attempt["evidence"]
        require(attempt["solver_status"] == "converged"
                and attempt["plan"]["choices"] == ([0, 1, 1] if guided else [0, 0, 0])
                and run["selected"] == (None if rejected else 0)
                and attempt["status"] == ("rejected" if rejected else "verified")
                and bool(attempt["reason"]) == rejected, "Unexpected decision")
        prefix = proof["frozen_prefix_sha256"]
        require(re.fullmatch("[0-9a-f]{64}", prefix) and proof["frozen_prefix_steps"] == 6,
                "Invalid frozen prefix")
        prefixes.add(prefix)
        require(proof["accepted_steps"] == 19 and proof["last_accepted_time_s"] == 180
                and proof["delivered_kg"] == {"d": 360} and proof["max_boundary_error_kg_s"] <= 1e-8
                and proof["outage_observations"] >= 6 and proof["max_outage_flow_kg_s"] <= 1e-8
                and not proof["unresolved_events"] and proof["absolute_balance_error_kg"] <= 1e-6
                and proof["pressure_margin_pa"]["value_si"] >= -.001
                and proof["capacity_margin_kg_s"]["value_si"] >= -1e-8
                and proof["ramp_margin_kg_s_per_s"]["value_si"] >= -1e-8,
                "Missing service or operating margin")
        # Independent trapezoids of the 60 s purchase ramps with no fuel or electrical drive.
        last = 30 * (3 + terminal) if guided else 123
        purchased_a = 60 + (120 if guided else 90) + last
        total = 300 + (180 if guided else 150) + price * last + 18
        cost = proof["cost"]
        require(abs(cost["purchased_kg"]["a"] - purchased_a) < 1e-8 and cost["purchased_kg"]["b"] == 90
                and abs(cost["total_eur"] - total) < 1e-8 and cost["operating_cost_eur"] == 18
                and cost["electricity_eur"] == proof["fuel_kg"] == 0, "Incorrect spend")
        stock = proof["terminal_stock_kg"]
        gap = purchased_a + 90 - 360 - (stock - OPENING)
        require(abs(proof["opening_stock_kg"] - OPENING) < 1e-6 and OPENING <= stock <= OPENING + 15
                and abs(proof["scheduled_mass_balance_difference_kg"] - gap) < 1e-6
                and (abs(gap) > tolerance) == rejected, "Stock drawdown or unaccounted mass")
        account[arm] = {"stock_kg": stock, "delivered_kg": 360, "cash_eur": total,
                        "gap_kg": gap, "status": attempt["status"]}
    require(len(prefixes) == 1, "Non-identical frozen past")
    comparison = result["comparison"]
    if name == "strict":
        require(comparison is None, "A rejected plan cannot yield savings")
        savings = None
    else:
        difference = account["cost_guided"]["stock_kg"] - account["reference"]["stock_kg"]
        savings = account["reference"]["cash_eur"] - account["cost_guided"]["cash_eur"]
        require(difference >= 0 and comparison["frozen_prefix_matches"]
                and abs(comparison["terminal_stock_difference_kg"] - difference) < 1e-6
                and abs(comparison["savings_eur"] - savings) < 1e-8,
                "Savings would draw down stock or change the past")
    return {**account, "savings_eur": savings, "prefix_sha256": prefixes.pop(),
            "result_sha256": digest(result), "input_sha256": digest(expected)}
