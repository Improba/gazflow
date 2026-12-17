"""Audit all 24 h profiles against characteristic transport and three independent balances."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import sys

from characteristics import PHASES, advance, flow_command, total_mass

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from verify import PINS as INITIAL_PINS, analyze, number, require, unique

PINS = {
    "criteria.md": "1e8708a25364b351888d85009c96f94462c50e1b01d8d47b21f09934c40e4922",
    "characteristics.py": "666c7f29d5ca270514ff6aca5440cca9311fb74d096c33af5c8be8c2bb564f9c",
}
GRIDS = [(4, 300), (8, 150), (16, 75)]


def check_profile(profile, reference):
    require(len(profile) == len(reference), "mesh changed")
    dp = dq = 0.
    weights = []
    for i, (point, (p, q)) in enumerate(zip(profile, reference, strict=True)):
        pressure = number(point["pressure_pa_abs"])
        rho = number(point["density_kg_m3"])
        flow = number(point["mass_flow_kg_s"])
        require(pressure > 0 and rho > 0 and abs(pressure - 150000*rho) <= .001, "gas law")
        dp, dq = max(dp, abs(pressure-p)), max(dq, abs(flow-q))
        weights.append(rho * (.5 if i in (0, len(profile)-1) else 1))
    require(dp <= .001 and dq <= 1e-9, f"characteristic solution: {dp} Pa / {dq} kg/s")
    return 500 * math.fsum(weights) / (len(profile)-1), dp, dq


def check_restart(row, dt):
    contact = row["contact"]
    if row["time_s"] == 5400+dt:
        require(contact and contact["constraints"] == ["minimum_inventory"]
                and contact["earliest_s"] == contact["time_s"] == contact["latest_s"] == 5400
                and row["tank_kg"] > 7200, "missing or unverified release")
    elif row["time_s"] > 5400:
        require(contact is None, "additional contact")


def balances(row, dt, old, pipe, tank, source, moved, entered, delivered):
    old_tank, old_pipe = old
    inlet = number(row["profile"][0]["mass_flow_kg_s"])
    outlet = number(row["profile"][-1]["mass_flow_kg_s"])
    injected = number(row["injected_kg"])
    transferred = number(row["transferred_kg"])
    defects = {
        "step_tank": tank-old_tank-injected+transferred,
        "step_transfer": transferred-dt*inlet,
        "step_pipe": pipe-old_pipe-dt*(inlet-outlet),
        "step_total": tank-old_tank+pipe-old_pipe-injected+dt*outlet,
        "cumulative_tank": tank-18000-source+moved,
        "cumulative_transfer": moved-entered,
        "cumulative_pipe": pipe-9000-entered+delivered,
        "cumulative_total": tank+pipe-27000-source+delivered,
    }
    for key, error in defects.items():
        limit = {"step_pipe": 1e-8, "cumulative_pipe": 1e-7}.get(key)
        ok = abs(error) <= limit if limit is not None else abs(error) < 1e-6
        require(ok, f"{key} at {row['time_s']} s: {error}")
    for key in ("pipe", "total"):
        reported = number(row[f"{key}_balance_kg"])
        require(abs(reported-defects[f"step_{key}"]) <= 1e-8 and
                (abs(reported) <= 1e-8 if key == "pipe" else abs(reported) < 1e-6),
                f"{key} residual inconsistent")
    return defects


def check_day(run):
    n, dt = run["cells"], number(run["step_s"])
    require(type(n) is int and (n, dt) in GRIDS and len(run["steps"])*dt == 86400, "grid or horizon")
    prefix = dict(run, case="depletion", steps=run["steps"][:int(5400/dt)])
    analyze(prefix)  # Original analytic witness and counterexample, including contact.
    old = (18000., 9000.)
    source = moved = entered = delivered = 0.
    peaks = {}
    trials = 0
    checkpoints = []
    for index, row in enumerate(run["steps"], 1):
        t = index*dt
        require(number(row["time_s"]) == t and type(row["trials"]) is int
                and 1 <= row["trials"] <= 16, "time or trial count")
        trials += row["trials"]
        feed = flow_command(t)
        if t <= 5400:
            reference = [(2700000-300*t, 4+i/n) for i in range(n+1)]
        else:
            reference = advance(reference, dt, feed)
        pipe, dp, dq = check_profile(row["profile"], reference)
        tank, tank_p = number(row["tank_kg"]), number(row["tank_pa_abs"])
        expected_tank = reference[0][0]/150
        expected_pipe = total_mass(t) - expected_tank
        require(7200 <= tank <= 20000 and abs(tank_p - 150*tank) <= .001
                and abs(tank_p - row["profile"][0]["pressure_pa_abs"]) <= .001
                and abs(pipe - number(row["linepack_kg"])) <= 1e-6
                and abs(tank - expected_tank) <= 1e-6 and abs(pipe - expected_pipe) <= 1e-6,
                f"inventories at {t} s")
        check_restart(row, dt)
        q0 = row["profile"][0]["mass_flow_kg_s"]
        ql = row["profile"][-1]["mass_flow_kg_s"]
        inlet = number(row["inlet_kg_s"])
        injected, transfer = number(row["injected_kg"]), number(row["transferred_kg"])
        require(0 <= inlet <= 10 and abs(q0-inlet) <= 1e-9 and abs(transfer/dt-inlet) <= 1e-11
                and abs(ql-number(row["outlet_kg_s"])) <= 1e-9 and abs(ql-5) <= 1e-9
                and abs(injected-feed*dt) <= 1e-9, f"ports at {t} s")
        source += injected
        moved += transfer
        entered += dt*q0
        delivered += dt*ql
        supplied = total_mass(t) - 27000 + 5*t
        require(abs(source-supplied) <= 1e-6 and abs(moved-(18000+supplied-expected_tank)) <= 1e-6
                and abs(delivered-5*t) <= 1e-6 and abs(tank+pipe-total_mass(t)) < 1e-6,
                f"cumulative service at {t} s")
        errors = balances(row, dt, old, pipe, tank, source, moved, entered, delivered)
        errors.update(pressure_pa=dp, flow_kg_s=dq, tank_kg=tank-expected_tank, pipe_kg=pipe-expected_pipe)
        for key, value in errors.items():
            peaks[key] = max(peaks.get(key, 0.), abs(value))
        if t in (5400, 5400+dt, 10800, 86400):
            checkpoints.append(dict(time_s=t, tank_kg=tank, pipe_kg=pipe, inlet_kg_s=inlet,
                                    supplied_kg=source, delivered_kg=delivered, moved_kg=moved))
        old = tank, pipe
    return dict(cells=n, step_s=dt, steps=len(run["steps"]), trials=trials,
                checkpoints=checkpoints, peak_absolute_errors=peaks)


def audit(data):
    require(data["schema"] == "r05-pipe-day/v1" and data["demand_kg_s"] == 5
            and data["feed_until_s_kg_s"] == [list(pair) for pair in PHASES], "wrong command")
    require([(r["cells"], r["step_s"]) for r in data["runs"]] == GRIDS, "incomplete grid family")
    return [check_day(run) for run in data["runs"]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("--replay", type=Path)
    args = parser.parse_args()
    for folder, pins in [(HERE, PINS), (HERE.parent, INITIAL_PINS)]:
        for name, digest in pins.items():
            require(sha256((folder/name).read_bytes()).hexdigest() == digest, f"changed reference: {name}")
    raw = args.input.read_bytes()
    if args.replay:
        require(not args.input.samefile(args.replay) and raw == args.replay.read_bytes(), "replay differs")
    result = audit(json.loads(raw, object_pairs_hook=unique))
    print(json.dumps({"input_sha256":sha256(raw).hexdigest(), "reference":PINS,
                      "identical_replay":bool(args.replay), "runs":result}, indent=2, allow_nan=False))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, IndexError, AttributeError) as why:
        sys.exit(f"R05-day refused: {why}")
