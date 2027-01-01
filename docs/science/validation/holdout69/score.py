"""Independent delay-line reference and score for the frozen network cross."""
import argparse
import gzip
import json
import math
from pathlib import Path

CASES = json.loads(Path(__file__).with_name("cases.json").read_text())
P0, C, HZ = 3e6, 400, 16
DIAGONAL = [(50, .25), (25, .125), (12.5, .0625)]
SPACE = [(25, .125), (12.5, .125), (6.25, .125)]
TIME = [(12.5, .25), (12.5, .125), (12.5, .0625)]
FOLLOWUP = (6.25, .03125)
GRIDS = set(DIAGONAL + SPACE + TIME + [(25, .25)])


def require(ok, message):
    if not ok:
        raise ValueError(message)


def injection(knots, time):
    for (t, *a), (u, *b) in zip(knots, knots[1:]):
        if t <= time <= u:
            return dict(zip("abc", (x + (y-x)*(time-t)/(u-t) for x, y in zip(a, b))))
    raise ValueError(time)


def reference(tree, knots, hz=HZ):
    """Pressure excursions and oriented end flows, with all return paths."""
    admittance = {e: math.pi*d*d/(4*C) for e, (_, d) in tree.items()}
    delays = {e: length*hz/C for e, (length, _) in tree.items()}
    require(all(t > 0 and t.is_integer() for t in delays.values()), "off-grid delay")
    ports = {n: [e for e in tree if n in e] for n in sorted(set("".join(tree)))}
    mass = sum(admittance[e]*length*P0/C for e, (length, _) in tree.items())
    previous = 0
    waves, result = [], []
    for i in range(20*hz+1):
        loads = injection(knots, i/hz)
        outgoing, signals = {}, {}
        for node, edges in ports.items():
            incoming = {}
            for e in edges:
                other = e[1] if node == e[0] else e[0]
                j = i - int(delays[e])
                incoming[e] = waves[j][other, e] if j >= 0 else 0
            pressure = 0
            if node != "s":
                reflected = sum(2*admittance[e]*incoming[e] for e in edges)
                pressure = (loads.get(node, 0) + reflected) / sum(admittance[e] for e in edges)
                signals[node] = pressure
            for e in edges:
                outgoing[node, e] = pressure - incoming[e]
                outward = admittance[e]*(pressure - 2*incoming[e])
                if node not in loads:
                    signals[e + "." + node] = outward if node == e[0] else -outward
        waves.append(outgoing)
        total = sum(loads.values()) + signals["sj.s"]
        mass += (previous + total)/(2*hz)
        previous = total
        result.append((signals, mass))
    return result


def front(values, dt, start, before, after):
    """Collect all directed crossings. Count a hit at a shared endpoint once."""
    bounds = (0, 3.5) if start == 1 else (3.5, 7)
    normalized = [(x-before)/(after-before) for x in values]
    hits, misses = [], 0
    for level in (.1, .5, .9):
        events = []
        for i in range(int(bounds[0]/dt), int(bounds[1]/dt)):
            x, y = normalized[i:i+2]
            if x < level <= y:
                events.append((i*dt, (i+1)*dt, (i + (level-x)/(y-x))*dt))
        hits.append(events)
        if len(events) == 1:
            lo, hi, _ = events[0]
            misses += int(not lo <= start + 2*level <= hi)
    result = {"crossings_s": hits, "outside": misses, "pass": False}
    if all(len(h) == 1 for h in hits):
        low, mid, high = (h[0][2] for h in hits)
        bias, width = mid-start-1, high-low-1.6
        result.update({"bias_s": bias, "width_error_s": width,
                       "pass": abs(bias) <= .0625 and abs(width) <= .125})
    return result


def score_grid(tree, knots, expected, rows, dt, hz=HZ):
    stride = int(hz*dt)
    require(len(rows) == 20/dt, "missing step")
    nodes = set("".join(tree))
    probes = expected[0][0]
    ranges = {k: (min(s[k] for s, _ in expected), max(s[k] for s, _ in expected)) for k in probes}
    scale = {k: max(abs(lo), abs(hi)) for k, (lo, hi) in ranges.items()}
    errors, common, excess = (dict.fromkeys(probes, 0) for _ in range(3))
    inventory = step = cumulative = defect = 0
    previous = integral = 0
    peak = {}
    max_supply = max_other = 0
    end_pressure, flows = [0], []
    for i, (t, p, q, m, residual, drift) in enumerate(rows, 1):
        require(t == i*dt and p.keys() == nodes and q.keys() == tree.keys(), "wrong grid")
        require(all(math.isfinite(x) for x in [*p.values(), m, residual, drift])
                and p["s"] == P0, "invalid state")
        exact, mass = expected[i*stride]
        observed = {n: p[n]-P0 for n in nodes if n != "s"}
        net = dict.fromkeys(nodes, 0)
        for e, (a, b) in q.items():
            require(math.isfinite(a) and math.isfinite(b), "invalid flow")
            observed[e + "." + e[0]] = a
            if e[1] not in "abc":
                observed[e + "." + e[1]] = b
            net[e[0]] += a
            net[e[1]] -= b
        require(observed.keys() == probes.keys(), "incomplete probes")
        loads = injection(knots, t)
        defect = max(defect, *(abs(net[n]-loads.get(n, 0)) for n in nodes if n != "s"))
        end_pressure.append(observed["a"])
        if 5 <= t <= 10:
            flows.append(observed["ja.j"])
        for k, x in observed.items():
            error = abs(x-exact[k])
            errors[k] = max(errors[k], error)
            if i*stride % (hz//4) == 0:
                common[k] = max(common[k], error)
            lo, hi = ranges[k]
            excess[k] = max(excess[k], (x-hi)/scale[k], (lo-x)/scale[k])
        supply_error = observed["sj.s"]-exact["sj.s"]
        integral += (supply_error + previous)*dt/2
        previous = supply_error
        other = (m-mass)-integral
        max_supply = max(max_supply, abs(integral))
        max_other = max(max_other, abs(other))
        if not peak or abs(m-mass) > inventory:
            peak = dict(time_s=t, error_kg=m-mass, supply_kg=integral, other_kg=other)
            inventory = abs(m-mass)
        step, cumulative = max(step, abs(residual)), max(cumulative, abs(drift))
    require(step <= 1e-7 and cumulative <= 1e-7 and defect <= 1e-8, "balance defect")
    require(min(flows) < 0 < max(flows), "no free flow reversal")
    a = expected[3*hz][0]["a"]
    fronts = [front(end_pressure, dt, 1, 0, a), front(end_pressure, dt, 4, a, -a)]
    fractions = {k: errors[k]/scale[k] for k in probes}
    failures = [k for k in probes if fractions[k] > .05 or excess[k] > .05]
    if inventory > .001:
        failures.append("inventory")
    if not all(f["pass"] for f in fronts):
        failures.append("fronts")
    return dict(max_si=errors, common_si=common, fraction=fractions, overshoot=excess,
                inventory_kg=inventory, step_kg=step, cumulative_kg=cumulative,
                peak=peak, max_supply_kg=max_supply, max_other_kg=max_other,
                continuity_kg_s=defect, fronts=fronts, failures=failures)


def compare(grids):
    """Count probes whose errors did not strictly decrease on common dates."""
    def changes(a, b):
        left, right = (grids[g]["common_si"] for g in (a, b))
        return sorted(k for k in left if right[k] >= left[k])

    out = {}
    for axis, pairs in {
        "paired": list(zip(DIAGONAL, DIAGONAL[1:])),
        "space": [(a, b) for a in GRIDS for b in GRIDS if a == (2*b[0], b[1])],
        "time": [(a, b) for a in GRIDS for b in GRIDS if a == (b[0], 2*b[1])],
    }.items():
        out[axis] = {str(b): changes(a, b) for a, b in sorted(pairs)}
    return out


def verify_posterior(runs, result):
    """Independently check the two nested comparisons on these rest starts."""
    status = "within_tolerance"
    for axis, grids in [("space", SPACE), ("time", TIME)]:
        samples = []
        for g in grids:
            series = {}
            for t, p, q, m, *_ in runs[g]:
                series[t] = ([p[n] for n in sorted(p)],
                             [x for e in sorted(q) for x in q[e]], [m])
            samples.append(series)
        summary = result[axis]
        require(summary["common_steps"] == len(samples[0]), "incorrect comparison dates")
        for i, (k, limit) in enumerate([("pressure_pa", 5), ("flow_kg_s", .001), ("linepack_kg", .001)]):
            gaps = [(b-a, c-b) for t in samples[0]
                    for a, b, c in zip(*(s[t][i] for s in samples))]
            expected = dict(pilot_max=max(abs(x) for x, y in gaps),
                            control_max=max(abs(y) for x, y in gaps),
                            non_contracting=sum(y != 0 and abs(y) >= abs(x) for x, y in gaps),
                            reversals=sum(x*y < 0 for x, y in gaps))
            require(summary[k] == expected, f"incorrect {axis} {k} indicators")
            if expected["non_contracting"] or expected["reversals"]:
                status = "unresolved"
            elif status != "unresolved" and expected["control_max"] > limit:
                status = "above_tolerance"
    require(result["status"] == status, "incorrect posterior verdict")


def evaluate(lines, followup=True):
    logs, posterior = {}, {}
    for line in lines:
        # libtest may print the test name before the first record in serial mode.
        _, tag, payload = line.partition("H69 ")
        if not tag:
            continue
        row = json.loads(payload)
        case = row["case"]
        if "status" in row:
            require(case not in posterior, "duplicate posterior")
            posterior[case] = row
        else:
            key = row["dx"], row["dt"]
            record = logs.setdefault(case, {})
            require(key not in record, "duplicate grid")
            record[key] = row["rows"]
    report = {}
    for name, tree in CASES["trees"].items():
        for label, knots in CASES["nominations"].items():
            case = f"{name}/{label}"
            required = GRIDS | {FOLLOWUP} if followup else GRIDS
            require(case in posterior and logs.get(case, {}).keys() == required, f"incomplete {case}")
            ref = reference(tree, knots)
            grids = {g: score_grid(tree, knots, ref, logs[case][g], g[1]) for g in GRIDS}
            verify_posterior(logs[case], posterior[case])
            changes = compare(grids)
            report[case] = {
                "grids": {str(g): r for g, r in grids.items()},
                "non_decreasing": changes,
                "analytical_pass": not grids[DIAGONAL[-1]]["failures"],
                "convergence_pass": not any(changes["paired"].values()),
                "posterior": posterior[case],
            }
            if followup:
                refined = score_grid(tree, knots, reference(tree, knots, 32),
                                     logs[case][FOLLOWUP], FOLLOWUP[1], 32)
                prior = grids[DIAGONAL[-1]]["common_si"]
                refined["non_decreasing"] = sorted(k for k in prior if refined["common_si"][k] >= prior[k])
                report[case]["followup"] = refined
    require(report.keys() == logs.keys() == posterior.keys(), "unexpected cases")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path, nargs="?", default=Path(__file__).with_name("trace.log.gz"))
    parser.add_argument("--original-only", action="store_true", help="expect just the first 28 runs")
    args = parser.parse_args()
    with (gzip.open(args.log, "rt") if args.log.suffix == ".gz" else args.log.open()) as trace:
        report = evaluate(trace, not args.original_only)
    print(json.dumps(report, indent=2, allow_nan=False, sort_keys=True))
    raise SystemExit(int(any(not r["analytical_pass"] or not r["convergence_pass"]
                             or r.get("followup", {}).get("failures")
                             or r.get("followup", {}).get("non_decreasing")
                             for r in report.values())))
