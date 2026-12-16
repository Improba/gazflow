#!/usr/bin/env python3
"""Independent linear characteristic oracle and C1 resolution diagnostics."""
import argparse
import json
from math import sqrt
from pathlib import Path

from check_manoeuvres import ACOUSTIC_JUMP, AREA, SOUND, check, crossing, regulator


GAMMA = 2 - sqrt(2)
BETA = -(1 - GAMMA)**2 / (GAMMA * (2 - GAMMA))
BASE_PRESSURE = 5e6
PRESSURE_JUMP = 1e4


def means(values):
    return [(left + right) / 2 for left, right in zip(values, values[1:])]


def sweep(rhs, implicit_courant):
    """Solve the scalar box equation along one characteristic with inlet set to zero."""
    diagonal = 0.5 + implicit_courant
    gain = (implicit_courant - 0.5) / diagonal
    particular = [0.0]
    for cell in rhs:
        particular.append(cell / diagonal + gain * particular[-1])
    return particular, gain


def stage(sources, implicit_courant, boundary):
    forward, backward = (sweep(rhs, implicit_courant) for rhs in sources)
    f, af = forward
    b, ab = backward
    n = len(f) - 1
    # Inflow amplitudes enforce p(0) = boundary and q(L) = 0.
    plus = (2 * boundary - b[-1] - ab**n * f[-1]) / (1 + (af * ab)**n)
    minus = f[-1] + af**n * plus
    return tuple([value + incoming * gain**i for i, value in enumerate(particular)]
                 for particular, gain, incoming in ((f, af, plus), (b, ab, minus)))


def theta_step(state, courant, boundary, theta):
    explicit = (1 - theta) * courant
    sources = [[(left + right) / 2 - explicit * (right - left)
                for left, right in zip(values, values[1:])] for values in state]
    return stage(sources, theta * courant, boundary)


def tr_bdf2_step(state, courant, boundary):
    middle = theta_step(state, GAMMA * courant, boundary, 0.5)
    sources = [[(1 - BETA) * new + BETA * old for old, new in zip(means(a), means(b))]
               for a, b in zip(state, middle)]
    return stage(sources, GAMMA * courant / 2, boundary)


def trace(run, policy=None, recovery_steps=1):
    """Replay the accepted times. Alternative recurrences change only the linear method."""
    cells = round(run["length_m"] / run["cell_m"])
    probe = round(500.0 / run["cell_m"])
    state = ([0.0] * (cells + 1), [0.0] * (cells + 1))
    output = []
    time = 0.0
    after_jump = 0
    for row in run["observations"]:
        end = row["t"]
        courant = SOUND * (end - time) / run["cell_m"]
        boundary = (row["p_in"] - BASE_PRESSURE) / PRESSURE_JUMP
        after_jump += boundary > 0
        if policy is None:
            euler = row["integrator"] == "implicit_euler"
            state = (theta_step(state, courant, boundary, 1.0) if euler
                     else tr_bdf2_step(state, courant, boundary))
        elif 0 < after_jump <= recovery_steps:
            # At the discontinuity use Euler. Later, the off-centered scheme enforces
            # constant-coefficient scalar monotonicity on the actual Courant number.
            if policy == "euler_pair" and after_jump > 1:
                check(courant >= 1 and (end - time) / 2 >= 0.1, "Euler half-step floor")
                state = theta_step(state, courant / 2, boundary, 1.0)
                state = theta_step(state, courant / 2, boundary, 1.0)
            else:
                theta = (1.0 if after_jump == 1 or policy == "euler"
                         else max(0.5 / courant, 1 - 0.5 / courant))
                check(0.5 <= theta <= 1, "theta outside the admissible Courant range")
                state = theta_step(state, courant, boundary, theta)
        else:
            state = tr_bdf2_step(state, courant, boundary)
        positive = state[0][probe]
        negative = state[1][cells - probe]
        output.append((end, (positive + negative) / 2, (positive - negative) / 2))
        time = end
    return output


def metrics(samples):
    arrival = ACOUSTIC_JUMP + 500.0 / SOUND
    # This window precedes even the shortest pipe's first reflected characteristic.
    pressure = [(time, p) for time, p, _ in samples if time <= 5.5]
    t10, t50, t90 = (crossing(pressure, level) for level in (0.1, 0.5, 0.9))
    check(all(value is not None for value in (t10, t50, t90)), "incomplete front")
    return {"delay_s": t50 - arrival, "spread_s": t90 - t10,
            "overshoot": max(0.0, max(p for _, p in pressure) - 1),
            "precursor": max(abs(p) for time, p in pressure if ACOUSTIC_JUMP < time < arrival)}


def acoustic(run):
    records = run["observations"]
    check(run["summary"]["status"] == "complete", f"{run['name']}: front stopped")
    computed = trace(run)
    floor = max(row["stage_floor_s"] for row in records)
    pressure_error = max(abs(BASE_PRESSURE + PRESSURE_JUMP * pressure - row["probe_p"])
                         for (_, pressure, _), row in zip(computed, records))
    flow_error = max(abs(AREA * PRESSURE_JUMP / SOUND * flow - row["probe_q"])
                     for (_, _, flow), row in zip(computed, records))
    check(pressure_error <= 0.01, f"{run['name']}: characteristic pressure")
    check(flow_error <= 1e-5, f"{run['name']}: characteristic flow")
    variants = {f"{policy}_{steps}": metrics(trace(run, policy, steps))
                for policy in ("euler", "theta", "euler_pair") for steps in range(1, 7)}
    return {"cells": round(run["length_m"] / run["cell_m"]),
            "restart_euler": run["summary"]["restart_euler"],
            "stage_floor_s": floor, "max_oracle_pressure_error_pa": pressure_error,
            "max_oracle_flow_error_kg_s": flow_error,
            "published": metrics(computed), "alternatives": variants}


def c1_local(snapshots):
    coarse, fine, finer = [snapshots[f"c1_local_{name}"] for name in ("euler_dx500", "tr_dx62", "tr_dx31")]
    def difference(left, right):
        check(left["summary"]["status"] == right["summary"]["status"] == "complete", "C1 local horizon")
        a, b = [run["observations"][-1] for run in (left, right)]
        check(a["t"] == b["t"], "C1 comparison instant")
        result = {key: a[key] - b[key] for key in ("q_in", "probe_p", "probe_q", "stock")}
        result["first_cell_mean_flow_kg_s"] = (result["q_in"] + result["probe_q"]) / 2
        return result
    delta = difference(coarse, finer)
    agreement = difference(fine, finer)
    check(abs(agreement["first_cell_mean_flow_kg_s"]) < 1e-5, "C1 fine grid agreement")
    time = coarse["observations"][-1]["t"]
    # Undamped frozen impedance on the entering characteristic, only for the scale of the ramp.
    linear_entry_delta = AREA / SOUND * (-800_000 / 3600) * time
    return {"evaluation_s": time, "coarse_minus_fine": delta,
            "fine_grids_difference": agreement, "undamped_linear_flow_delta_kg_s": linear_entry_delta,
            "observed_fine_flow_delta_kg_s": finer["observations"][-1]["q_in"] - 50.0}


def c1_domain(runs):
    result = {}
    for name, run in runs.items():
        observations = run["observations"]
        summary = run["summary"]
        report = regulator(run)
        if run["cell_m"] <= 200:
            check(report["status"] == "complete" and len(report["plateaus"]) == 2,
                  f"{name}: C1 plateau coverage")
        else:
            error = summary.get("error", "")
            check(report["status"] == "interrupted" and "filtered recovery" in error
                  and "inverse CFL at line" in error and "study minimum" in error, f"{name}: rejection")
        result[name] = {"cell_m": run["cell_m"], "status": summary["status"],
                        "until_s": observations[-1]["t"] if observations else 0.0,
                        "accepted": len(observations), "error": summary.get("error"),
                        "plateau_errors": report["plateaus"]}
    return result


def read(path):
    with path.open(encoding="utf-8") as file:
        return {run["name"]: run for run in map(json.loads, file)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fronts", type=Path)
    parser.add_argument("local", type=Path)
    parser.add_argument("domain", type=Path)
    args = parser.parse_args()
    fronts = {name: acoustic(run) for name, run in read(args.fronts).items()}
    check([result["cells"] for result in fronts.values()] == list(range(19, 26)), "need 19 to 25 cells")
    local = c1_local(read(args.local))
    domain = c1_domain(read(args.domain))
    check(len(domain) == 5, "five C1 adaptive resolutions")
    print(json.dumps({"fronts": fronts, "c1_local": local, "c1_domain": domain},
                     indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
