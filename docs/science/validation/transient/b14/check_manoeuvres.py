#!/usr/bin/env python3
"""Independent oracles and resolution study for the synthetic B14 manoeuvres."""
import argparse
from bisect import bisect_left
import json
from math import isclose, pi, sqrt
from pathlib import Path


CHI = 150_000.0
AREA = pi * 0.5**2 / 4
SOUND = sqrt(CHI)
THRESHOLD = 5_180_000.0
EVENT_DELAY = 13.0
ACOUSTIC_JUMP = 1.25
BRACKET_TOLERANCE = 0.4


def check(condition, message):
    if not condition:
        raise ValueError(message)


def measures(row):
    station = row["station"]
    return {
        "pressure_pa": row["p_out"],
        "station_delivered_kg_s": station["q_delivered"],
        "probe_flow_kg_s": row["probe_q"],
        "regulated_outlet_kg_s": row["q_out"],
        "stock_kg": row["stock"],
        "shaft_w": station["shaft_w"],
        "fuel_kg_s": station["fuel"],
    }


def balances(run):
    records = run["observations"]
    if not records:
        return None
    stock0 = AREA / CHI * run["initial_pressure_integral"]
    density_stock = max(abs(row["stock"] - AREA / CHI * row["pressure_integral"])
                        for row in records)
    mass = max(abs(row["stock"] - stock0 - row["mass_boundary_total"]) for row in records)
    check(density_stock <= 1e-10 * stock0, f"{run['name']}: pressure integral")
    check(mass <= 1e-9 * stock0, f"{run['name']}: cumulative mass")
    return {"stock_initial_kg": stock0, "inventory_error_kg": density_stock, "mass_balance_kg": mass,
            "stock_final_observed_kg": records[-1]["stock"]}


def active_mass_quadrature(records, action):
    # Independent endpoint trapezoid on the continuous interval preceding the delayed command.
    points = [row for row in records if 24.0 <= row["t"] < action]
    net = lambda row: row["station"]["q_input"] - row["station"]["fuel"] - row["q_out"]
    boundary = sum((b["t"] - a["t"]) * (net(a) + net(b)) / 2.0
                   for a, b in zip(points, points[1:]))
    stock_change = points[-1]["stock"] - points[0]["stock"]
    return {"start_s": points[0]["t"], "end_s": points[-1]["t"],
            "stock_change_kg": stock_change, "boundary_trapezoid_kg": boundary,
            "stock_minus_boundary_kg": stock_change - boundary}


def mode_changes(records):
    return [{"start_s": a["t"], "end_s": b["t"], "mode": b["regulator_mode"]}
            for a, b in zip(records, records[1:]) if a["regulator_mode"] != b["regulator_mode"]]


def diagnostics(run):
    summary = run["summary"]
    if summary["status"] == "complete":
        return summary["events"], summary["monitoring"], summary["restart_euler"]
    prefix = summary["diagnostics"]
    return prefix["events"], prefix["conditional_monitoring"], prefix["restart_euler_steps"]


def active(run):
    records = run["observations"]
    name = run["name"]
    check(bool(records), f"{name}: missing prefix")
    head_errors, fuel_errors, port_errors = [], [], []
    for row in records:
        machine = row["station"]
        delivered = machine["q_delivered"]
        # Ideal adiabatic work, using the pressure and delivered flow, with no recycle.
        head = 1750 * 300 * ((row["p_in"] / machine["p_suction"]) ** (500 / 1750) - 1)
        shaft = head * delivered / 0.8
        fuel = (100_000 + 2.5 * shaft) / 50e6
        head_errors.append(abs(machine["shaft_w"] - shaft))
        fuel_errors.append(abs(machine["fuel"] - fuel))
        port_errors.append(abs(machine["q_input"] - delivered - machine["fuel"]))
        check(isclose(machine["shaft_w"], shaft, rel_tol=1e-7, abs_tol=0.01), f"{name}: shaft")
        check(isclose(machine["fuel"], fuel, rel_tol=1e-7, abs_tol=1e-8), f"{name}: fuel")
        check(isclose(machine["q_input"], delivered + machine["fuel"], abs_tol=1e-7), f"{name}: port")
        check(isclose(delivered, row["q_in"], rel_tol=0.0, abs_tol=1e-7), f"{name}: pipe inlet")
    events, monitor, restart_euler = diagnostics(run)
    check(len(events) == 1, f"{name}: expected one crossing")
    event = events[0]
    by_time = {row["t"]: row for row in records}
    trigger = event["trigger_time_s"]
    left = event["bracket_start_s"]
    action = event["action_time_s"]
    width = trigger - left
    check(by_time[left]["p_out"] >= THRESHOLD > by_time[trigger]["p_out"], f"{name}: bracket")
    check(isclose(action - trigger, EVENT_DELAY, abs_tol=1e-12), f"{name}: delay")
    check(event["tolerance_met"] == (width <= BRACKET_TOLERANCE + 1e-9), f"{name}: tolerance")
    before = by_time.get(action)
    after = next((row for row in records if row["t"] > action), None)
    if after is not None:
        check(before is not None and before["q_out"] > 28 and after["q_out"] <= 28 + 1e-6,
              f"{name}: command side")
    unresolved = monitor["unresolved_intervals"]
    if not event["tolerance_met"]:
        check(any(interval["reason"] == "time_tolerance" and interval["start_time_s"] == left
                  and interval["end_time_s"] == trigger for interval in unresolved),
              f"{name}: missing unresolved bracket")
    steps = [b["t"] - a for a, b in zip([0.0] + [row["t"] for row in records], records)]
    return {"status": run["summary"]["status"], "until_s": records[-1]["t"],
            "error": run["summary"].get("error"), "accepted_steps": len(records),
            "min_actual_step_s": min(steps),
            "max_actual_step_s": max(steps), "max_shaft_error_w": max(head_errors),
            "max_fuel_error_kg_s": max(fuel_errors), "max_station_port_residual_kg_s": max(port_errors),
            "max_implicit_stage_floor_s": max(row["stage_floor_s"] for row in records),
            "q_before_action_kg_s": before["q_out"] if before else None,
            "q_after_action_kg_s": after["q_out"] if after else None,
            "event": event, "bracket_width_s": width, "monitoring": monitor,
            "regulator_mode_changes": mode_changes(records),
            "endpoint_mass_quadrature": active_mass_quadrature(records, action),
            "restart_euler_steps": restart_euler, **balances(run)}


def interpolation(records, times, time, breaks):
    index = bisect_left(times, time)
    if not 0 < index < len(times):
        return None
    a, b = records[index - 1], records[index]
    if any(a["t"] <= cut <= b["t"] for cut in breaks):
        return None
    phase = (time - a["t"]) / (b["t"] - a["t"])
    before, after = measures(a), measures(b)
    return {key: before[key] + phase * (after[key] - before[key]) for key in before}


def difference(left, right):
    observations = [run["observations"] for run in (left, right)]
    grids = [[row["t"] for row in series] for series in observations]
    events = [diagnostics(run)[0][0] for run in (left, right)]
    cuts = [(120.0, event["action_time_s"]) for event in events]
    maxima = {}
    count = 0
    for i in range(24 * 4, 176 * 4 + 1):
        instant = i / 4
        if min(cuts[0][1], cuts[1][1]) <= instant <= max(cuts[0][1], cuts[1][1]):
            continue
        a, b = [interpolation(series, grid, instant, breaks)
                for series, grid, breaks in zip(observations, grids, cuts)]
        if a is None or b is None:
            continue
        count += 1
        for key in a:
            maxima[key] = max(maxima.get(key, 0), abs(a[key] - b[key]))
    check(count > 0, "no common covered instants")
    return {"compared_instants": count,
            "trigger_delta_s": events[0]["trigger_time_s"] - events[1]["trigger_time_s"],
            "action_delta_s": events[0]["action_time_s"] - events[1]["action_time_s"],
            "max_abs_difference": maxima}


def crossing(values, threshold):
    for (start, a), (end, b) in zip(values, values[1:]):
        if a < threshold <= b:
            return start + (end - start) * (threshold - a) / (b - a)
    return None


def acoustic(run):
    _, _, restart_euler = diagnostics(run)
    first = ACOUSTIC_JUMP + 500.0 / SOUND
    reflected = ACOUSTIC_JUMP + (2 * run["length_m"] - 500) / SOUND
    end = 5.5
    check(end < reflected, "acoustic window includes reflected wave")
    full = run["observations"]
    check(full[-1]["t"] >= end, f"{run['name']}: insufficient front coverage")
    records = [row for row in full if row["t"] <= end]
    signals = {
        "pressure": [(row["t"], (row["probe_p"] - 5e6) / 1e4) for row in records],
        "flow": [(row["t"], row["probe_q"] / (AREA * 1e4 / SOUND)) for row in records],
    }
    report = {}
    for quantity, values in signals.items():
        low, mid, high = (crossing(values, threshold) for threshold in (0.1, 0.5, 0.9))
        check(low is not None and mid is not None and high is not None, f"{run['name']}: front")
        report[quantity] = {
            "phase_delay_s": mid - first,
            "rise_10_to_90_s": high - low,
            "equivalent_rise_width_m": SOUND * (high - low),
            "overshoot_ratio": max(0, max(value for _, value in values) - 1),
            "undershoot_ratio": max(0, -min(value for _, value in values)),
            "max_precursor_ratio": max(abs(value) for time, value in values if ACOUSTIC_JUMP < time < first),
        }
    return {"oracle_arrival_s": first, "first_reflection_s": reflected, "compare_until_s": end,
            "accepted": len(full), "until_s": full[-1]["t"], "status": run["summary"]["status"],
            "error": run["summary"].get("error"), "restart_euler_steps": restart_euler,
            **report, **balances(run)}


def regulator(run):
    out = {"status": run["summary"]["status"], "accepted": len(run["observations"]),
           "until_s": run["observations"][-1]["t"] if run["observations"] else 0.0}
    out.update(run["summary"])
    stiffness = CHI * 0.02 * run["length_m"] / (0.5 * AREA**2)
    by_time = {row["t"]: row for row in run["observations"]}
    errors = []
    for time, nominal_pressure, nominal_flow in [
        (7200.0, 5e6, sqrt((5.2e6**2 - 5e6**2) / stiffness)),
        (14400.0, sqrt(6e6**2 - stiffness * 50**2), 50.0),
    ]:
        if time not in by_time:
            continue
        row = by_time[time]
        p_error, q_error = row["p_out"] - nominal_pressure, row["q_out"] - nominal_flow
        check(abs(p_error) <= 1.0, f"{run['name']}: C1 pressure plateau")
        check(abs(q_error) <= (1e-9 if time == 14400 else 1e-8 * nominal_flow),
              f"{run['name']}: C1 flow plateau")
        errors.append({"time_s": time, "pressure_error_pa": p_error, "flow_error_kg_s": q_error})
    out["plateaus"] = errors
    out["regulator_mode_changes"] = mode_changes(run["observations"])
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observations", type=Path)
    parser.add_argument("--historical-prefixes", action="store_true",
                        help="Measure the interrupted pre-fix trajectories, without accepting them as complete")
    args = parser.parse_args()
    with args.observations.open(encoding="utf-8") as file:
        rows = list(map(json.loads, file))
    runs = {run["name"]: run for run in rows}
    check(len(runs) == len(rows) == 12, "exactly twelve distinct runs required")
    active_runs = {name: active(run) for name, run in runs.items() if name.startswith("active")}
    check(len(active_runs) == 7, "seven active grid configurations")
    wave_runs = {name: acoustic(run) for name, run in runs.items() if name.startswith("acoustic")}
    check(len(wave_runs) == 2, "two acoustic lengths")
    if not args.historical_prefixes:
        for name, result in active_runs.items():
            check(result["status"] == "complete" and result["until_s"] == 180.0,
                  f"{name}: incomplete active horizon")
            check(result["q_after_action_kg_s"] is not None
                  and isclose(result["q_after_action_kg_s"], 28.0, abs_tol=1e-9, rel_tol=0),
                  f"{name}: missing delayed command")
        for name, result in wave_runs.items():
            check(result["status"] == "complete" and result["until_s"] == 6.25,
                  f"{name}: incomplete acoustic horizon")
    c1 = {name: regulator(run) for name, run in runs.items() if name.startswith("c1")}
    check(len(c1) == 3 and c1["c1_imposed_dx500"]["status"] == "complete", "C1 baseline")
    check(len(c1["c1_imposed_dx500"]["plateaus"]) == 2, "C1 plateaus")
    comparisons = {}
    for label, sequence in [
        ("time_at_125m", ("dx125_dt4", "dx125_dt2", "dx125_dt1")),
        ("space_at_4s", ("dx400_dt4", "dx250_dt4", "dx125_dt4")),
        ("smoothing_cutoff_at_4s", ("dx500_dt4", "dx400_dt4")),
        ("to_finest_joint_reference", ("dx125_dt1", "dx62_dt05")),
    ]:
        comparisons[label] = {
            f"{left}:{right}": difference(runs[f"active_{left}"], runs[f"active_{right}"])
            for left, right in zip(sequence, sequence[1:])
        }
    print(json.dumps({"active": active_runs, "refinement": comparisons, "acoustic": wave_runs,
                      "regulator_c1": c1}, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
