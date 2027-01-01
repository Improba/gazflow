"""Recompute the registered screening and accuracy checks from D82 trajectories."""
import cmath
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "precision80"))
from score import cases, crossings, errors, reference, require, summary, verify_grid, LOOP_FRONTS

HZ, SPEED = 64, 400
STEPS = (1/8, 1/16, 1/32, 1/64)
A = 1 - math.sqrt(2)/2
GRIDS = ("E", "control", "selected")


def inputs():
    yield from cases()
    new = json.loads((HERE / "reserved.json").read_text())
    yield "reserved", new["pipes"], new["loads"]


def screening(plan, pipes, loads):
    """Audit the analytical choice using complex arithmetic."""
    trials, ranking = plan["trials"], plan["ranking"]
    entries, feasible = [], []
    for dt in STEPS:
        for fraction in (0.99*2*A, 1/1.75, 0.5, 0.25):
            i = len(entries)
            dx = SPEED*dt*fraction
            grid = {"step_s": dt, "max_cell_length_m": dx}
            require(trials[i] == grid, "unregistered grid")
            sizes = [(length, math.ceil(length/dx)) for _, (length, _) in sorted(pipes.items())]
            cells = sum(n for _, n in sizes)
            steps = int(loads[-1][0]/dt)
            require(all(load[0] % dt == 0 for load in loads) and steps <= 1280, "calendar")
            row = {"grid": grid, "cells": cells, "steps": steps}
            entries.append(row)
            if cells > 1024:
                require(ranking[i] == {"Err": "Cells"}, "cell budget")
                row["refusal"] = "Cells"
                continue
            result = ranking[i]["Ok"]
            require(result["grid"] == grid and result["steps"] == steps
                    and result["cells"] == cells, "grid assessment")
            floor = max(length/n for length, n in sizes)/(2*A*SPEED)
            require(math.isclose(result["floor_s"], floor, rel_tol=1e-14), "inverse CFL floor")
            rates = {}
            for pipe, (length, n) in enumerate(sizes):
                h = length/n
                require(h/(2*A*SPEED) < dt, "inverse CFL")
                for f in (0.25, 0.5, 1, 2):
                    x = 2*SPEED*dt/h*math.tan(math.pi*f*h/SPEED)
                    r = (1-1j*(1-2*A)*x)/(1+1j*A*x)**2
                    rates[pipe, f] = cmath.log(r)/dt + 1j*math.tau*f
            worst = rates[result["worst"]["pipe"], result["worst"]["frequency_hz"]]
            require(math.isclose(max(map(abs, rates.values())), abs(worst), rel_tol=0, abs_tol=1e-12),
                    "wrong limiting mode")
            for key, value in [("lag_rad_s", worst.imag), ("attenuation_per_s", -worst.real),
                               ("error_per_s", abs(worst))]:
                require(math.isclose(result["worst"][key], value, rel_tol=0, abs_tol=1e-12),
                        "modal error")
            row["error_per_s"] = result["worst"]["error_per_s"]
            feasible.append((max(map(abs, rates.values())), cells*steps, i))
    require(len(entries) == len(trials) == len(ranking), "candidate count")
    chosen = min(feasible)[2]
    return {"trials": entries, "selected_index": chosen}, ranking[chosen]["Ok"]


FRONTS = {"loop": LOOP_FRONTS, "reserved": ((2.5, 3.25, 2.9375), (3.25, 4.125, 3.6875))}


def evaluate(name, pipes, loads, records):
    plan, selected = screening(records["plan"], pipes, loads)
    require(records["selected"]["assessment"] == selected, "different selection")
    chosen = selected["grid"]
    exact = reference(pipes, loads, hz=HZ)
    scales = {k: max(abs(x-v[0]) for x in v) for k, v in exact.items() if k != "kg"}
    require(all(v > 0 for v in scales.values()), "unexcited signal")
    scores = {}
    for key in GRIDS:
        record = records[key]
        dt = 1/16 if key == "E" else chosen["step_s"]
        dx = {"E": 100/7, "control": 200*dt, "selected": chosen["max_cell_length_m"]}[key]
        stride = int(dt*HZ)
        assessment = record["assessment"]
        require(assessment["grid"] == {"step_s": dt, "max_cell_length_m": dx}, "settings")
        values, balance = verify_grid(record, pipes, loads, dx=dx, stride=stride, hz=HZ)
        require(assessment["cells"] == sum(record["cells"].values()) <= 1024
                and assessment["steps"] == len(record["rows"])-1 <= 1280, "work")
        maxima = {k: errors(values[k], exact[k], stride) for k in exact}
        overshoot = {k: max(0, min(exact[k])-min(values[k]), max(values[k])-max(exact[k]))/s
                     for k, s in scales.items()}
        scores[key] = row = {"assessment": assessment, "balance": balance, "overshoot": overshoot,
                             "overshoot_fail": sorted(k for k, v in overshoot.items() if v > .05)}
        for i, calendar in enumerate(("accepted", "dense")):
            error = {k: v[i] for k, v in maxima.items()}
            local = {k: error[k]/scales[k] for k in scales}
            row[calendar] = {"error": error, "max": summary(error), "relative": max(local.values()),
                             "fail": sorted(k for k, v in local.items() if v > .05),
                             "inventory_fail": error["kg"] > .001}
        if name in FRONTS:
            windows = FRONTS[name]
            oracle = exact["sj.s"]
            for front in crossings(oracle, oracle, 1, hz=HZ, windows=windows):
                require(front["status"] == "pass" and abs(front["phase_s"]) < 1e-12
                        and abs(front["width_error_s"]) < 1e-12, "invalid reference front")
            row["fronts"] = list(crossings(values["sj.s"], oracle, stride, hz=HZ, windows=windows))
    changes = {}
    for key in ["control", "E"]:
        for calendar in ("accepted", "dense"):
            trial, old = (scores[g][calendar]["error"] for g in ("selected", key))
            changes[key+"_"+calendar] = {
                "increase": sorted(k for k in scales if trial[k] > old[k]),
                "tie": sorted(k for k in scales if trial[k] == old[k]),
                "decreased": sum(trial[k] < old[k] for k in scales),
                "inventory_change_kg": trial["kg"] - old["kg"],
            }
    return {"signals": len(scales), "excursions": scales, "screening": plan,
            "scores": scores, "changes": changes}


def read(lines):
    records = {case: {} for case, *_ in inputs()}
    for line in lines:
        _, tag, payload = line.partition("D82 ")
        if tag:
            row = json.loads(payload)
            case, key = row["case"], row["grid"]
            require(case in records and key not in records[case], "unexpected or duplicate case/grid")
            records[case][key] = row
    for case, data in records.items():
        require(data.keys() == set(GRIDS) | {"plan"}, "incomplete case "+case)
    return records


if __name__ == "__main__":
    with open(sys.argv[1]) as source:
        data = read(source)
    result = {case: evaluate(case, pipes, loads, data[case]) for case, pipes, loads in inputs()}
    print(json.dumps(result, indent=2, allow_nan=False, sort_keys=True))
