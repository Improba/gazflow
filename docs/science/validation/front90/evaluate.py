"""Check the frozen grid, reproduce each box solution and score the exact incident front."""
from itertools import pairwise
import gzip
import json
from math import isclose, isfinite
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "transient" / "b14"))
import check_regularity as box
from check_manoeuvres import AREA, SOUND, check

GRIDS = {"A": (62.5, 0.3125), "B": (31.25, 0.3125),
         "C": (31.25, 0.15625), "D": (62.5, 0.15625), "reserved": (50., 0.25)}
POLICIES = ("production", "full", "split")
LEVELS = (0.1, 0.5, 0.9)
MAX_EXCURSION = 0.05
P0 = 5e6


def read(path):
    runs = {}
    path = Path(path)
    contents = gzip.decompress(path.read_bytes()).decode() if path.suffix == ".gz" else path.read_text()
    for line in contents.splitlines():
        if "FRONT90 " in line:
            run = json.loads(line.split("FRONT90 ", 1)[1])
            key = run["grid"], run["n"], run["policy"]
            check(key not in runs, f"duplicate {key}")
            runs[key] = run
    expected = {(grid, n, policy) for grid in GRIDS for policy in POLICIES
                for n in ((18, 20, 21, 24, 40, 60, 120) if grid == "reserved" else range(19, 26))}
    check(runs.keys() == expected, "missing or extra trial")
    return runs


def spread(a, b):
    """Mean of u (1-u) over one linear interval, with u saturated to [0,1]."""
    if a == b:
        return a * (1-a) if 0 < a < 1 else 0.
    lo, hi = max(0., min(a, b)), min(1., max(a, b))
    if hi <= lo:
        return 0.
    # Exact Simpson quadrature of the quadratic on the unsaturated part.
    m = (lo + hi) / 2
    return (hi-lo) / abs(b-a) * (lo*(1-lo) + 4*m*(1-m) + hi*(1-hi)) / 6


def metrics(values, arrival):
    check(values[0][0] < arrival < values[-1][0], "front outside probe record")
    hits = []
    for level in LEVELS:
        # Count equality on the arriving side once. A plateau at the threshold
        # or a touch followed by a reversal is ambiguous.
        brackets = []
        for (t, a), (u, b) in pairwise(values):
            if a < level <= b or b < level <= a or a == b == level:
                brackets.append([t, u, None if a == b else t+(u-t)*(level-a)/(b-a), b > a])
        hits.append(brackets)
    result = {
        "above": max(0., max(y for _, y in values)-1),
        "below": max(0., -min(y for _, y in values)),
        "precursor": max(abs(y) for t, y in values if t < arrival),
        "diffusion_s": sum((u-t)*spread(a, b) for (t, a), (u, b) in pairwise(values)),
        "brackets": hits,
        "unresolved": sum(len(h) != 1 or not h[0][3] for h in hits),
        "misses": sum(len(h) == 1 and h[0][3] and not h[0][0] <= arrival <= h[0][1] for h in hits),
    }
    t10, t50, t90 = (h[0][2] if len(h) == 1 and h[0][3] else None for h in hits)
    if t50 is not None:
        result["delay_s"] = t50-arrival
    if t10 is not None and t90 is not None:
        result["width_s"] = t90-t10
    result["pass"] = (not result["unresolved"] and not result["misses"]
                      and max(result["above"], result["below"]) <= MAX_EXCURSION
                      and abs(result["delay_s"]) <= 0.0625 and result["width_s"] <= 0.125
                      and result["diffusion_s"] <= 0.03125)
    return result


def sampling_control(times, arrival):
    """Score an exact unit step on the accepted calendar, without any simulated amplitudes."""
    exact = metrics([(t, float(t >= arrival)) for t in times], arrival)
    control = {"exact_step": exact, "joint_lower_bounds": None}
    for left, right in pairwise(times):
        if not left < arrival < right:
            continue
        # All three brackets must contain arrival, hence use this same segment.
        # The excursion budget bounds its slope and the possible 50% crossing.
        h = right - left
        low, middle, high = LEVELS
        min_seconds_per_unit = h / (1 + 2 * MAX_EXCURSION)
        earliest = left + h * (middle - low) / (1 + MAX_EXCURSION - low)
        latest = left + h * (middle + MAX_EXCURSION) / (high + MAX_EXCURSION)
        # Integrate only the 10% to 90% part. The rest is nonnegative.
        integral = (high**2 - low**2) / 2 - (high**3 - low**3) / 3
        control["joint_lower_bounds"] = {
            "interval_s": [left, right],
            "width_s": (high - low) * min_seconds_per_unit,
            "diffusion_s": integral * min_seconds_per_unit,
            "abs_delay_s": max(0., earliest - arrival, arrival - latest),
        }
        break
    # At a sample time adjacent brackets may both contain arrival.
    return control


def frozen_trial(wave, courant):
    """Direct trapezoid and BDF solves with frozen inflow, independent of the Rust formula."""
    s = box.GAMMA * courant / 2

    def stage(rhs):
        particular, gain = box.sweep(rhs, s)
        return [v + wave[0] * gain**i for i, v in enumerate(particular)]

    middle = stage([(a+b)/2 - s*(b-a) for a, b in pairwise(wave)])
    return stage([(1-box.BETA)*m + box.BETA*u
                  for m, u in zip(box.means(middle), box.means(wave), strict=True)])


def forecast(state, courant, jump):
    worst = 0.
    mean = P0 + jump * sum(map(sum, state)) / (2*len(state[0]))
    for wave in state:
        span = max(wave) - min(wave)
        if abs(jump) * span / 2 > 1e-5 * mean:
            trial = frozen_trial(wave, courant)
            worst = max(worst, (max(trial)-max(wave))/span, (min(wave)-min(trial))/span)
    return worst


def assess(run):
    grid, n, policy = run["grid"], run["n"], run["policy"]
    dx, dt = GRIDS[grid]
    reverse = grid == "reserved"
    length = n * (50. if reverse else 62.5)
    cells = int(length/dx)
    check((run["length"], run["cells"], run["step"]) == (length, cells, dt), "geometry")
    rows, summary = run["rows"], run["summary"]
    report = {k: run[k] for k in ("grid", "n", "policy", "cells", "summary")}
    if grid == "D":
        check(not rows and "inverse CFL" in summary.get("error", ""), "expected floor refusal")
        return report
    if "error" in summary:
        report.update(last_s=rows[-1]["t"] if rows else 0., passed=False)
        return report
    if reverse:
        start, jump, distance, cut, end, sign = 1., -8000., 400., 4., 5., -1
    else:
        start, jump, distance, cut, end, sign = 1.25, 10000., 500., 5.5, 6.25, 1
    check(cut < start+(2*length-distance)/SOUND, "reflected front in window")
    arrival = start + distance/SOUND
    probe = int(distance/dx)
    state = ([0.] * (cells+1), [0.] * (cells+1))
    errors = {"p_pa": 0., "q_kg_s": 0., "step_kg": 0., "cumulative_kg": 0.}
    p_trace, q_trace = [], []
    time, eulers = 0., 0
    expected_euler = False
    methods, predictions = [], []
    for r in rows:
        check(all(type(r[k]) in (int, float) and isfinite(r[k]) for k in
                  ("t", "floor", "p", "q", "source", "balance", "cumulative")), "nonfinite")
        h = r["t"] - time
        check(r["method"] in ("implicit_euler", "tr_bdf2"), "unknown step")
        euler = r["method"] == "implicit_euler"
        methods.append("E" if euler else "T")
        if policy != "production":
            check(euler == expected_euler, "frozen forecast mismatch")
        eulers += euler
        check(0.1 <= h <= dt and isclose(r["floor"], dx/(2*SOUND), rel_tol=1e-12)
              and (1 if euler else box.GAMMA/2)*h > r["floor"], "step or stage floor")
        command = float(r["t"] > start)
        check(abs(r["source"]-P0-jump*command) <= 0.01, "source")
        state = (box.theta_step(state, SOUND*h/dx, command, 1.) if euler
                 else box.tr_bdf2_step(state, SOUND*h/dx, command))
        time = r["t"]
        expected_euler = time == start
        if euler and policy != "production":
            predictions.append(forecast(state, SOUND*dt/dx, jump))
            expected_euler = eulers < 64 and predictions[-1] > 0.05
        plus, minus = state[0][probe], state[1][cells-probe]
        q_scale = sign*jump*AREA/SOUND
        errors["p_pa"] = max(errors["p_pa"], abs(P0+jump*(plus+minus)/2-r["p"]))
        errors["q_kg_s"] = max(errors["q_kg_s"], abs(q_scale*(plus-minus)/2-r["q"]))
        errors["step_kg"] = max(errors["step_kg"], abs(r["balance"]))
        errors["cumulative_kg"] = max(errors["cumulative_kg"], abs(r["cumulative"]))
        if start <= time <= cut:
            p_trace.append((time, (r["p"]-P0)/jump))
            q_trace.append((time, r["q"]/q_scale))
    check(time == end and p_trace[0][0] == start, "calendar")
    check(summary["accepted"] == len(rows) and summary["restart"] == eulers, "counters")
    report.update(errors=errors, forecasts=predictions, methods="".join(methods), arrival_s=arrival,
                  sampling=sampling_control([t for t, _ in p_trace], arrival),
                  p=metrics(p_trace, arrival), q=metrics(q_trace, arrival))
    report["solver"] = (not summary["rejected"] and not summary["reductions"]
                        and 0 < eulers < 64 and methods[-1] == "T"
                        and errors["p_pa"] <= 0.01 and errors["q_kg_s"] <= 1e-5
                        and max(errors["step_kg"], errors["cumulative_kg"]) <= 1e-7)
    report["passed"] = report["solver"] and report["p"]["pass"] and report["q"]["pass"]
    return report


def compare(pairs):
    counts = {}
    for metric in ("above", "below", "precursor", "delay_s", "width_s", "diffusion_s"):
        outcomes = [0, 0, 0, 0]
        for base, trial in pairs:
            for signal in ("p", "q"):
                x, y = (row.get(signal, {}).get(metric) for row in (base, trial))
                if x is None or y is None:
                    outcomes[3] += 1
                else:
                    outcomes[1 + (abs(y) > abs(x)) - (abs(y) < abs(x))] += 1
        counts[metric] = outcomes
    return counts


def evaluate(path):
    reports = {key: assess(run) for key, run in sorted(read(path).items())}
    comparisons = {}
    for grid in ("A", "B", "C", "reserved"):
        for policy in POLICIES[1:]:
            comparisons[f"{grid}/{policy}"] = compare([
                (reports[g, n, "production"], row) for (g, n, p), row in reports.items()
                if g == grid and p == policy])
    for policy in POLICIES:
        for first, last in ("AB", "BC", "AC"):
            comparisons[f"{first}{last}/{policy}"] = compare([
                (reports[first, n, policy], reports[last, n, policy]) for n in range(19, 26)])
    return {"comparisons": comparisons, "trials": list(reports.values())}


if __name__ == "__main__":
    print(json.dumps(evaluate(sys.argv[1]), allow_nan=False, sort_keys=True, indent=2))
