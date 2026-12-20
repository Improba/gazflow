"""Exploratory pressure update, conditioned on an entire initial state and schedule."""
import argparse
import json
from math import isfinite, sqrt
from pathlib import Path

import estimate as e

RESTART = "8aa91c38e167fc2061744f6e2e334b5a07b8720eefc3c7ac939c908c2bd7fb93"
P, Q = "pressure_pa_abs", "mass_flow_kg_s"
SIGMA = {"p":250, "q":.12}
MODES = ("raw", "flow", "combined")


def prior(runs):
    if ([(r["stride"], r["dt_s"]) for r in runs] != [(1,20),(1,10),(1,5),(2,5)]
            or any(r["restart_sha256"] != RESTART for r in runs)):
        raise ValueError("unexpected forecast origin")
    fine = runs[-1]
    if ("error" in fine or fine["accepted_steps"] != 84960//5 or fine["rejected_steps"]
            or not 0 <= fine["max_balance_kg"] < .001 or len(fine["samples"]) != 59):
        raise ValueError("invalid fine run")
    for n, s in enumerate(fine["samples"], 2):
        t = 1440*n
        demand = 400 + min(200, max(0, min(t - 21600, 57600 - t)/18))
        if (s["time_s"] != t or abs(s[P][0] - 8.4e6) > .0001 or abs(s[Q][-1] - demand) > 1e-6
                or any(len(s[key]) != 122 or any(not isfinite(v) or v <= 0 for v in s[key])
                       for key in (P,Q))):
            raise ValueError("invalid forecast sample")
        yield s


def sensitivity(background):
    """Pressure-equivalent correction gradient at the 122 output points."""
    p, q = background[P], background[Q]
    result = {}
    integral = [p[0] * e.SCALE] + [0.]*4
    for i in range(122):
        basis = e.bernstein(i/121)
        if i:
            for j in range(1,5):
                integral[j] -= e.K * (q[i-1]*previous[j] + q[i]*basis[j]) / (2*121)
        previous = basis
        result[f"q{i}"] = q[i], basis
        result[f"p{i}"] = p[i], [v/p[i] for v in integral]
    return result


def update(model, readings):
    # Prior standard deviations, one coordinate of 10 kPa and four of 2 kg/s.
    precision = [1., .25, .25, .25, .25]
    normal = [[precision[i] if i == j else 0. for j in range(5)] for i in range(5)]
    rhs = [0.]*5
    for key in e.CHANNELS:
        if key in readings:
            value, row = model[key]
            weight = 1/SIGMA[key[0]]**2
            for i in range(5):
                rhs[i] += weight*row[i]*(readings[key]-value)
                for j in range(5):
                    normal[i][j] += weight*row[i]*row[j]
    covariance = e.inverse(normal)
    delta = [e.dot(row, rhs) for row in covariance]
    out = {}
    for key in e.TARGETS:
        value, row = model[key]
        x = value + e.dot(row, delta)
        if not x > 0:
            raise ValueError("nonpositive corrected target")
        out[key] = [x, 1.96*sqrt(e.variance(row, covariance))]
    return out


def predict(observations, runs):
    if len(observations) != 60:
        raise ValueError("missing observations")
    for observed, background in zip(observations[1:], prior(runs), strict=True):
        data = observed["readings"]
        if observed["time_s"] != background["time_s"] or set(data) - set(e.CHANNELS):
            raise ValueError("invalid sensor packet")
        if set(data) != set(e.CHANNELS):
            continue
        model = sensitivity(background)
        alarm, _, clean, _ = e.screen(data)
        flows = {k:v for k,v in clean.items() if k.startswith("q")}
        yield dict(time_s=observed["time_s"], alarm=alarm, raw=update(model, {}),
                   flow=update(model, flows), combined=update(model, clean))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("observations", type=Path)
    cli.add_argument("runs", type=Path)
    args = cli.parse_args()
    for packet in predict(*([json.loads(s) for s in path.read_text().splitlines()]
                            for path in (args.observations, args.runs))):
        print(json.dumps(packet, allow_nan=False, sort_keys=True))
