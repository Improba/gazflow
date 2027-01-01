"""Independent registered comparisons, using only the standard library."""
from collections import Counter
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "holdout69"
sys.path.insert(0, str(OLD))
import acoustics

HZ = 32
P0 = 3e6
GRIDS = {"A": (25, 4), "B": (12.5, 4), "C": (12.5, 2),
         "D": (200/7, 4), "E": (100/7, 2)}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def cases():
    old = json.loads((OLD / "cases.json").read_text())
    for name, pipes in old["trees"].items():
        for profile, loads in old["nominations"].items():
            yield f"{name}/{profile}", pipes, loads
    loop = json.loads((HERE / "loop.json").read_text())
    yield "loop", loop["pipes"], loop["loads"]


def injection(loads, t):
    for (a, *left), (b, *right) in zip(loads, loads[1:]):
        if a <= t <= b:
            return dict(zip("abc", (x+(y-x)*(t-a)/(b-a) for x, y in zip(left, right))))
    raise ValueError(t)


def reference(pipes, loads, *, hz=HZ):
    graph = [(p, *p, *geometry) for p, geometry in pipes.items()]
    degree = Counter("".join(pipes))
    history = [injection(loads, i/hz) for i in range(hz*loads[-1][0]+1)]
    series = []
    for pressure, flow, mass in acoustics.solve(graph, {"s"}, history, hz=hz, c=400, p0=P0):
        # Even at an injection node, every individual port flow is free
        # when the prescribed injection constrains only their sum.
        values = {n: P0+p for n, p in pressure.items() if n != "s"}
        values.update({e+"."+n: q for (e, n), q in flow.items() if n == "s" or degree[n] > 1})
        values["kg"] = mass
        series.append(values)
    return {k: [r[k] for r in series] for k in series[0]}


def verify(case, grid, run, pipes, loads):
    dx, stride = GRIDS[grid]
    values, balance = verify_grid(run, pipes, loads, dx=dx, stride=stride, hz=HZ)
    if case != "loop":
        q = [v["ja.j"] for t, v, *_ in run["rows"] if 5 <= t <= 10]
        require(min(q) < 0 < max(q), "missing reversal")
    return values, balance


def verify_grid(run, pipes, loads, *, dx, stride, hz):
    require(run["cells"] == {p: math.ceil(l/dx) for p, (l, _) in pipes.items()}, "mesh")
    rows = run["rows"]
    require(len(rows) == loads[-1][0]*hz//stride+1, "step count")
    nodes = set("".join(pipes))
    keys = nodes | {"kg"} | {e+"."+n for e in pipes for n in e}
    balance = [0., 0., 0.]
    for i, (t, values, step, cumulative) in enumerate(rows):
        require(t == i*stride/hz and values.keys() == keys, "calendar or probes")
        require(all(type(v) in (float, int) and math.isfinite(v)
                    for v in [*values.values(), step, cumulative]), "nonfinite")
        require(values["s"] == P0, "source")
        net = dict.fromkeys(nodes, 0.)
        for e in pipes:
            net[e[0]] += values[e+"."+e[0]]
            net[e[1]] -= values[e+"."+e[1]]
        imposed = injection(loads, t)
        residual = max(abs(net[n]-imposed.get(n, 0)) for n in nodes-{"s"})
        balance = list(map(max, balance, [residual, abs(step), abs(cumulative)]))
    require(all(v <= limit for v, limit in zip(balance, [1e-8, 1e-7, 1e-7])), "mass defect")
    return {k: [v[k] for _, v, *_ in rows] for k in keys}, balance


def expand(values, stride):
    result = []
    for x, y in zip(values, values[1:]):
        result.extend(x+(y-x)*(j/stride) for j in range(stride))
    return result + [values[-1]]


def errors(values, exact, stride):
    delta = [abs(x-y) for x, y in zip(expand(values, stride), exact, strict=True)]
    return max(delta[::stride]), max(delta)


LOOP_FRONTS = ((3., 3.875, 3.5625), (3.875, 4.875, 4.3125))


def crossings(values, exact, stride, *, hz=HZ, windows=LOOP_FRONTS):
    for start, end, mid in windows:
        lo, hi = int(hz*start), int(hz*end)
        before, after = exact[lo], exact[hi]
        norm = [(x-before)/(after-before) for x in values]
        hits, misses = [], 0
        for level in (.1, .5, .9):
            brackets = []
            for i in range(lo//stride, hi//stride):
                x, y = norm[i:i+2]
                if x < level <= y:
                    brackets.append((i*stride/hz, (i+1)*stride/hz,
                                     (i+(level-x)/(y-x))*stride/hz))
            hits.append(brackets)
            if len(brackets) == 1:
                a, b, _ = brackets[0]
                misses += int(not a <= mid+(level-.5)*.5 <= b)
        result = {"hits": hits, "misses": misses, "status": "unresolved"}
        if all(len(h) == 1 for h in hits):
            x, y, z = (h[0][2] for h in hits)
            phase, width = y-mid, z-x-.4
            passed = abs(phase) <= .0625 and abs(width) <= .125
            result.update(phase_s=phase, width_error_s=width, status="pass" if passed else "fail")
        yield result


def peaks(pilot, fine):
    shared = [(i/8, y-x) for i, (x, y) in enumerate(zip(pilot, fine[::2], strict=True))]
    interior, excursion = [], []
    for i, v in enumerate(fine[1::2]):
        t = (2*i+1)/16
        a, b = pilot[i:i+2]
        x, y = sorted([fine[2*i], fine[2*i+2]])
        interior.append((t, v-(a+.5*(b-a))))
        excursion.append((t, v-min(y, max(x, v))))
    return {k: max(samples, key=lambda pair: abs(pair[1])) for k, samples in
            [("shared", shared), ("interior", interior), ("excursion", excursion)]}


def group(k):
    return "kg" if k == "kg" else "flow" if "." in k else "pressure"


def summary(values):
    return {g: max(abs(v) for k, v in values.items() if group(k) == g)
            for g in ("pressure", "flow", "kg")}


def compare(pilot, fine, reported, exact):
    require(reported.keys() == pilot.keys(), "missing comparison")
    result = {}
    for k in sorted(pilot):
        gaps = peaks(pilot[k], fine[k])
        for kind, (time, delta) in gaps.items():
            r = reported[k][kind]
            require(time == r["time_s"] and delta == r["difference"], "wrong peak "+k+" "+kind)
        if k in exact:
            result[k] = {kind: d for kind, (_, d) in gaps.items()}
    out = {kind: summary({k: gaps[kind] for k, gaps in result.items()})
           for kind in ("shared", "interior", "excursion")}
    out["largest_excursions"] = {}
    for physical in ("pressure", "flow", "kg"):
        key = max((k for k in result if group(k) == physical),
                  key=lambda k: abs(result[k]["excursion"]))
        out["largest_excursions"][physical] = {"probe": key, **reported[key]["excursion"]}
    out["missed"] = [k for k, g in result.items()
                     if abs(g["shared"]) <= (5 if group(k) == "pressure" else .001) < abs(g["interior"])]
    out["larger_interior"] = [k for k, g in result.items() if abs(g["shared"]) < abs(g["interior"])]
    return out


def evaluate(case, pipes, loads, records):
    exact = reference(pipes, loads)
    traces, maxima, scores, pairs = {}, {}, {}, {}
    scale = {k: max(abs(x-v[0]) for x in v) for k, v in exact.items() if k != "kg"}
    for grid, (_, stride) in GRIDS.items():
        values, balance = verify(case, grid, records[grid], pipes, loads)
        traces[grid] = values
        maxima[grid] = {k: errors(values[k], exact[k], stride) for k in exact}
        overshoot = {k: max(0, min(exact[k])-min(values[k]), max(values[k])-max(exact[k]))/s
                     for k, s in scale.items()}
        scores[grid] = row = {"balance": balance, "overshoot": max(overshoot.values()),
                              "overshoot_fail": sorted(k for k, v in overshoot.items() if v > .05)}
        for i, calendar in enumerate(["accepted", "dense"]):
            error = {k: v[i] for k, v in maxima[grid].items()}
            local = {k: error[k]/scale[k] for k in scale}
            row[calendar] = {"max": summary(error), "relative": max(local.values()),
                             "fail": sorted(k for k, v in local.items() if v > .05),
                             "inventory_fail": error["kg"] > .001}
        if case == "loop":
            row["fronts"] = list(crossings(values["sj.s"], exact["sj.s"], stride))
    for a, b in ["AC", "DE"]:
        pairs[a+b] = compare(traces[a], traces[b], records["pair"+a]["gaps"], exact)
    changes = {}
    for a, b in ["AB", "BC", "AC", "AD", "CE", "DE"]:
        for i, calendar in enumerate(["accepted", "dense"]):
            increases, ties = [], []
            for k, v in maxima[b].items():
                base = maxima[a][k][i]
                if v[i] > base:
                    increases.append(k)
                if v[i] == base:
                    ties.append(k)
            changes[a+b+"_"+calendar] = {"increase": sorted(increases), "tie": sorted(ties)}
    return {"signals": len(scale), "scores": scores, "pairs": pairs, "changes": changes}


def read(lines):
    records = {case: {} for case, *_ in cases()}
    for line in lines:
        # A single Rust test thread may prefix the first record with its name.
        _, tag, payload = line.partition("P80 ")
        if not tag:
            continue
        row = json.loads(payload)
        case = row["case"]
        key = row["grid"] if "grid" in row else "pair"+row["pair"]
        require(case in records and key not in records[case], "unexpected or duplicate case/grid")
        records[case][key] = row
    for case, data in records.items():
        require(data.keys() == GRIDS.keys() | {"pairA", "pairD"}, "incomplete case "+case)
    return records


if __name__ == "__main__":
    with open(sys.argv[1]) as source:
        data = read(source)
    result = {case: evaluate(case, pipes, loads, data[case]) for case, pipes, loads in cases()}
    print(json.dumps(result, indent=2, allow_nan=False, sort_keys=True))
