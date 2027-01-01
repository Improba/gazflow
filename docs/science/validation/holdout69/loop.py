"""Compare the numerical graph trace with an independent travel-delay solution."""
import json
import math
from pathlib import Path
import sys

import acoustics

HERE = Path(__file__).parent


def reference(data, hz):
    edges = data["network"]["edges"]
    pipes = [(e["id"], e["from"], e["to"], e["length_m"], e["diameter_m"]) for e in edges]
    knots = data["conditions"]
    fixed = knots[0]["pressure_pa_abs"]
    controlled = knots[0]["mass_injection_kg_s"].keys()
    ticks = [k["time_s"]*hz for k in knots]
    if (ticks[0] != 0 or any(int(t) != t for t in ticks)
            or any(t >= u for t, u in zip(ticks, ticks[1:]))
            or any(k["pressure_pa_abs"] != fixed or k["mass_injection_kg_s"].keys() != controlled
                   for k in knots) or set(fixed.values()) != {3e6}):
        raise ValueError("incompatible histories")
    loads = []
    for a, b in zip(knots, knots[1:]):
        left, right = (k["mass_injection_kg_s"] for k in (a, b))
        count = int((b["time_s"] - a["time_s"])*hz)
        loads.extend({n: left[n]+(right[n]-left[n])*i/count for n in controlled}
                     for i in range(count))
    loads.append(knots[-1]["mass_injection_kg_s"])
    return list(acoustics.solve(pipes, fixed, loads, hz=hz, c=400., p0=3e6))


def score(data, rows, hz=8):
    exact = reference(data, hz)
    fixed = data["conditions"][0]["pressure_pa_abs"]
    prescribed = data["conditions"][0]["mass_injection_kg_s"]
    edges = {e["id"]: (e["from"], e["to"]) for e in data["network"]["edges"]}
    degree = {n: sum(n in ends for ends in edges.values()) for n in prescribed}
    if len(exact) != len(rows):
        raise ValueError("missing samples")
    series, mass_error = {}, 0.
    for i, ((p, q, m), (t, pressures, flows, mass)) in enumerate(zip(exact, rows)):
        if (t != i/hz or pressures.keys() != p.keys() or flows.keys() != edges.keys()
                or any(pressures[n] != fixed[n] for n in fixed)
                or not all(acoustics.positive(x) for x in [mass, *pressures.values()])):
            raise ValueError("incompatible sample")
        mass_error = max(mass_error, abs(mass-m))
        for node in p.keys() - fixed.keys():
            series.setdefault(("Pa", node), []).append((p[node], pressures[node]-3e6))
        # A prescribed leaf flow has no free signal to score. Still validate
        # every port and compare the net flow with the imposed injection.
        residual = dict.fromkeys(p, 0.)
        for pipe, ends in edges.items():
            for node, value, sign in zip(ends, flows[pipe], (1, -1), strict=True):
                if type(value) not in (int, float) or not math.isfinite(value):
                    raise ValueError("invalid port flow")
                residual[node] += sign * (value - q[pipe, node])
                if degree.get(node) != 1:
                    series.setdefault(("kg/s", pipe, node), []).append((q[pipe, node], value))
        if not all(abs(residual[n]) <= 1e-8 for n in p.keys() - fixed.keys()):
            raise ValueError("nodal balance defect")
    worst = {"Pa": 0., "kg/s": 0.}
    error = overshoot = 0.
    failed = []
    for key, pairs in sorted(series.items()):
        if not all(math.isfinite(x) for pair in pairs for x in pair):
            raise ValueError("nonfinite signal")
        ref, samples = zip(*pairs)
        norm = max(map(abs, ref))
        if not norm:
            raise ValueError("undefined relative scale")
        gap = max(abs(a-b) for a, b in pairs)
        excess = max(0., max(samples)-max(ref), min(ref)-min(samples))
        worst[key[0]] = max(worst[key[0]], gap)
        error = max(error, gap/norm)
        overshoot = max(overshoot, excess/norm)
        if max(gap, excess)/norm > .05:
            failed.append(key)
    return dict(maximum=worst, signals=len(series), relative=error, overshoot=overshoot,
                inventory_kg=mass_error, failed=failed, passed=not failed and mass_error <= .001)


if __name__ == "__main__":
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "loop75.txt"
    rows = [json.loads(line[4:]) for line in path.read_text().splitlines() if line.startswith("A75 ")]
    result = score(json.loads((HERE / "loop75.json").read_text()), rows)
    print(json.dumps(result, indent=2, allow_nan=False))
    raise SystemExit(int(not result["passed"]))
