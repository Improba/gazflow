"""Recompute the tank, port, pipe and system balances from the exported accepted states."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import sys

from reference import C, H, L, S, exact, total_error

HERE = Path(__file__).parent
PINS = {
    "criteria.md": "5d9ca0efbc5896a32870aeb14a2053890e3528c346bead2ad65498af371a0c86",
    "reference.py": "e19918dffe521debe782152b38b3a7dd18d45d59ec741018d0a3bcb6639fad48",
}
GRIDS = {(kind, cells*k, step/k): count*k
         for kind, step, cells, count in (("depletion", 300, 4, 18), ("wave", 1, 16, 16))
         for k in (1, 2, 4)}
GRIDS["balanced", 4, 300] = 18


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def number(x):
    require(type(x) in (float, int) and math.isfinite(x), "nonfinite or missing value")
    return x


def unique(items):
    result = dict(items)
    require(len(items) == len(result), "duplicated JSON key")
    return result


def profile(data, case, n, t):
    require(len(data) == n+1, "wrong cell count")
    peak_p, peak_q, masses = 0., 0., []
    for j, node in enumerate(data):
        p = number(node["pressure_pa_abs"])
        rho = number(node["density_kg_m3"])
        q = number(node["mass_flow_kg_s"])
        require(p > 0 and rho > 0 and abs(p-150000*rho) <= .001, "invalid gas state")
        masses.append((.5 if j in (0, n) else 1.) * rho)
        p_ref, q_ref, _, _ = exact(t, j/n, case)
        peak_p = max(peak_p, abs(p-p_ref))
        peak_q = max(peak_q, abs(q-q_ref))
    return math.fsum(masses) * (L*S/n), peak_p, peak_q


def analyze(run):
    key = case, n, dt = run["case"], number(run["cells"]), number(run["step_s"])
    require(type(n) is int and key in GRIDS and len(run["steps"]) == GRIDS[key], "unexpected trajectory")
    feed = 5 if case == "balanced" else 2
    old_pipe, p_error, q_error = profile(run["initial"], case, n, 0)
    require(abs(old_pipe - 9000.) <= 1e-6 and p_error <= .001 and q_error <= 1e-9, "bad starting profile")
    old_tank = 18000.
    totals = [0., 0., 0., 0.]
    errors = dict(pressure_pa=0., flow_kg_s=0., tank_kg=0., pipe_kg=0.)
    peaks = {"step_" + k: 0. for k in ["tank", "port", "pipe", "total"]}
    peaks.update({"cumulative_" + k: 0. for k in ["tank", "port", "pipe", "total"]})
    contact, contrary = None, None
    for i, row in enumerate(run["steps"], 1):
        t = i*dt
        require(number(row["time_s"]) == t and type(row["trials"]) is int and 1 <= row["trials"] <= 16,
                "time grid or unresolved coupling")
        tank = number(row["tank_kg"])
        tank_p = number(row["tank_pa_abs"])
        pipe, dp, dq = profile(row["profile"], case, n, t)
        first, last = row["profile"][0], row["profile"][-1]
        q0 = first["mass_flow_kg_s"]
        ql = last["mass_flow_kg_s"]
        injected = number(row["injected_kg"])
        moved = number(row["transferred_kg"])
        require(7200 <= tank <= 20000 and abs(tank_p - 150*tank) <= .001
                and abs(tank_p - first["pressure_pa_abs"]) <= .001
                and abs(pipe - number(row["linepack_kg"])) <= 1e-6, "inventory or pressure mismatch")
        require(0 <= q0 <= 10 and abs(q0 - number(row["inlet_kg_s"])) <= 1e-9
                and abs(ql - number(row["outlet_kg_s"])) <= 1e-9 and abs(ql - 5) <= 1e-9
                and abs(moved/dt - q0) <= 1e-9 and abs(injected/dt - feed) <= 1e-9, "port mismatch")
        totals = [a+b for a, b in zip(totals, [injected, moved, q0*dt, ql*dt], strict=True)]
        source, transfer, entered, delivered = totals
        residuals = {
            "step_tank": tank-old_tank-injected+moved,
            "step_port": moved-dt*q0,
            "step_pipe": pipe-old_pipe-dt*(q0-ql),
            "step_total": tank-old_tank+pipe-old_pipe-injected+dt*ql,
            "cumulative_tank": tank-18000-source+transfer,
            "cumulative_port": transfer-entered,
            "cumulative_pipe": pipe-9000-entered+delivered,
            "cumulative_total": total_error(tank, pipe, source, delivered),
        }
        for k, r in residuals.items():
            peaks[k] = max(peaks[k], abs(r))
            if k.endswith("_pipe"):
                require(abs(r) <= (1e-8 if k == "step_pipe" else 1e-7), f"{k} at {t} s: {r} kg")
            else:
                require(abs(r) < 1e-6, f"{k} at {t} s: {r} kg")
        require(abs(number(row["pipe_balance_kg"])) <= 1e-8
                and abs(residuals["step_pipe"] - row["pipe_balance_kg"]) <= 1e-8
                and abs(number(row["total_balance_kg"])) < 1e-6
                and abs(residuals["step_total"] - row["total_balance_kg"]) <= 1e-8,
                "reported and recomputed residuals differ")
        _, _, tank_ref, pipe_ref = exact(t, 0., case)
        errors["pressure_pa"] = max(errors["pressure_pa"], dp)
        errors["flow_kg_s"] = max(errors["flow_kg_s"], dq)
        errors["tank_kg"] = max(errors["tank_kg"], abs(tank - tank_ref))
        errors["pipe_kg"] = max(errors["pipe_kg"], abs(pipe - pipe_ref))
        require(abs(source - t*feed) <= 1e-6 and abs(delivered - t*5) <= 1e-6, "wrong service")
        if case != "wave":
            require(abs(transfer - (18000 - tank_ref + t*feed)) <= 1e-6, "wrong cumulative transfer")
        if case == "depletion" and t == 3600:
            contrary = total_error(18000 + source - delivered, pipe, source, delivered)
            require(abs(contrary + 3600.) <= 1e-6, "missing negative control")
        event = row["contact"]
        if case == "depletion" and t == 5400:
            require(event and event["constraints"] == ["minimum_inventory"] and tank == 7200.,
                    "missing minimum inventory contact")
            lo, time, hi = [number(event[k]) for k in ("earliest_s", "time_s", "latest_s")]
            require(lo <= time <= hi and lo <= 5400 <= hi and hi-lo <= .1+1e-10
                    and abs(time-5400) <= 1e-9, "wrong contact time")
            contact = event
        else:
            require(event is None and tank > 7200, "unexpected earlier contact")
        old_tank, old_pipe = tank, pipe
    if case != "wave":
        require(errors["pressure_pa"] <= .001 and errors["flow_kg_s"] <= 1e-9
                and errors["tank_kg"] <= 1e-6 and errors["pipe_kg"] <= 1e-6, f"affine error: {errors}")
    return {"case": case, "cells": n, "step_s": dt, "steps": len(run["steps"]),
            "solves": sum(step["trials"] for step in run["steps"]), "max_error": errors,
            "max_abs_balance_kg": peaks, "contact": contact, "wrong_model_kg_at_3600s": contrary,
            "final": {"tank_kg": tank, "pipe_kg": pipe, "injected_kg": source,
                      "transferred_kg": transfer, "delivered_kg": delivered}}


def audit(runs):
    require(len(runs) == len(GRIDS), "incomplete grid family")
    reports = [analyze(r) for r in runs]
    require({(r["case"], r["cells"], r["step_s"]) for r in reports} == set(GRIDS), "lost or repeated grid")
    wave = sorted([r for r in reports if r["case"] == "wave"], key=lambda r: r["cells"])
    for coarse, fine in zip(wave, wave[1:]):
        ratios = {}
        for k, x in coarse["max_error"].items():
            require(x > 0 and fine["max_error"][k] <= .60*x, f"insufficient refinement: {k}")
            ratios[k] = fine["max_error"][k] / x
        fine["error_ratios"] = ratios
    for k, limit in {"pressure_pa": .0125*H, "flow_kg_s": .0125*S*H/C, "tank_kg": .1, "pipe_kg": .1}.items():
        require(wave[-1]["max_error"][k] <= limit, f"fine grid outside target for {k}")
    return reports


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    args = parser.parse_args()
    for path, digest in PINS.items():
        require(sha256((HERE/path).read_bytes()).hexdigest() == digest, f"reference changed: {path}")
    raw = args.input.read_bytes()
    reports = audit(json.loads(raw, object_pairs_hook=unique))
    print(json.dumps({"input_sha256": sha256(raw).hexdigest(), "reference": PINS,
                      "runs": reports}, allow_nan=False, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, ArithmeticError, IndexError, OSError) as exc:
        sys.exit(f"R05 rejected: {exc}")
