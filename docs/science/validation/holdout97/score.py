"""Audit all 18 matched-network traces. Exit 1 for any failed criterion."""

import argparse
import gzip
import hashlib
import json
import math
from pathlib import Path

import generate

HERE = Path(__file__).resolve().parent
DIGEST = "3c514b033359de9051e12976dcca22f60dbf0dce545ca8521fe00335b341f958"
REST = 3_000_000
SPEED = 400
GRIDS = (16, 32)
GAP = {"p": 0.001, "q": 1e-8, "kg": 1e-7}
AUDIT = {"supply_pa": 0., "node_kg_s": 1e-8, "step_kg": 1e-7, "cumulative_kg": 1e-7}


def inputs():
    raw = (HERE / "inputs.jsonl").read_bytes()
    if hashlib.sha256(raw).hexdigest() != DIGEST or raw != generate.manifest().encode():
        raise ValueError("reserved input mismatch")
    return {case["id"]: case for case in map(json.loads, raw.splitlines())}


def unique(pairs):
    values = dict(pairs)
    if len(values) != len(pairs):
        raise ValueError("duplicate key")
    return values


def records(path):
    opener = gzip.open if path.suffix == ".gz" else open
    with opener(path, "rt", encoding="utf-8") as stream:
        return [json.loads(line[4:], object_pairs_hook=unique)
                for line in stream if line.startswith("H97 ")]


def load(knots, time, integral=False):
    """Exact withdrawal or its continuous primitive. No prehistory."""
    value = 0.
    for (a, u), (b, v) in zip(knots, knots[1:]):
        if time <= a:
            break
        h = min(time, b) - a
        y = u + (v-u)*h/(b-a)
        if integral:
            value += h*(u+y)/2
        else:
            value = y
    return value


def reference(case, time):
    """Compute one common solution across all sections and the full inventory."""
    diameter = case["network"]["edges"][0]["diameter_m"]
    area = math.pi*diameter**2/4
    length = case["cuts"][-1]*12.5
    delay = length/SPEED
    knots = case["knots"]

    def wave(t, integral=False):
        return math.fsum((-1)**k * load(knots, t-2*k*delay, integral)
                         for k in range(1 + math.floor(t/(2*delay))))

    mass = REST*area*length/SPEED**2 + 2*wave(time-delay, True) - load(knots, time, True)
    sections = {"kg": mass}
    for i, cut in enumerate(case["cuts"]):
        lag = cut*12.5/SPEED
        left = wave(time-delay+lag)
        right = wave(time-delay-lag)
        p = REST + SPEED/area * (right-left)
        q = right + left
        if i == 0:
            sections.update({"p.s": p, "q.p0.s": q})
        elif i == len(case["cuts"])-1:
            sections.update({"p.t": p, "q.p0.t": q})
        else:
            sections.update({f"p.x{i}": p, f"q.x{i}": q})
    return sections


def projection(case):
    """Map each observation to a single-pipe probe and a multiplier."""
    edges = case["network"]["edges"]
    target = {"kg": ("kg", 1.)}
    for node, x in case["x"].items():
        pos = node if node in ("s", "t") else f"x{case['cuts'].index(x)}"
        target[f"p.{node}"] = (f"p.{pos}", 1.)
        for edge in edges:
            if node in (edge["from"], edge["to"]):
                key = f"q.p0.{node}" if node in ("s", "t") else f"q.{pos}"
                fraction = (edge["diameter_m"]/edges[0]["diameter_m"])**2
                target[f"q.{edge['id']}.{node}"] = (key, fraction)
    if len(edges) == 1:
        for i in range(1, len(case["cuts"])-1):
            for unit in ("p", "q"):
                key = f"{unit}.x{i}"
                target[key] = (key, 1.)
    return target


def project(mapping, source):
    return {key: scale*source[probe] for key, (probe, scale) in mapping.items()}


def blended_pressure(knots, time):
    """Post hoc diagnostic of schedule interpolation, outside acceptance tests."""
    for (a, _), (b, _) in zip(knots, knots[1:]):
        if a < time < b:
            w = (time-a)/(b-a)
            return (1-w)*REST + w*REST
    return REST


def checked_trace(case, run):
    hz = run["hz"]
    edges = case["network"]["edges"]
    cells = {e["id"]: e["length_m"] * hz / 200 for e in edges}
    if set(run) != {"id", "hz", "cells", "rows"} or run["cells"] != cells:
        raise ValueError("record or mesh mismatch")
    if len(run["rows"]) != 8*hz + 1:
        raise ValueError("incomplete trace")
    labels = projection(case).keys() - {"kg"}
    values = []
    audit = dict.fromkeys(AUDIT, 0.)
    for i, (time, probes, mass, step, cumulative) in enumerate(run["rows"]):
        if time != i/hz or probes.keys() != labels:
            raise ValueError("calendar or probe mismatch")
        if any(type(x) not in (int, float) or not math.isfinite(x)
               for x in (time, mass, step, cumulative, *probes.values())):
            raise ValueError("invalid number")
        if mass <= 0 or any(v <= 0 for k, v in probes.items() if k.startswith("p.")):
            raise ValueError("nonpositive pressure or inventory")
        audit["supply_pa"] = max(audit["supply_pa"], abs(probes["p.s"]-REST))
        net = dict.fromkeys(case["x"], 0.)
        for edge in edges:
            a, b = edge["from"], edge["to"]
            net[a] += probes[f"q.{edge['id']}.{a}"]
            net[b] -= probes[f"q.{edge['id']}.{b}"]
        net.pop("s")
        net["t"] += load(case["knots"], time)
        audit["node_kg_s"] = max(audit["node_kg_s"], *map(abs, net.values()))
        audit["step_kg"] = max(audit["step_kg"], abs(step))
        audit["cumulative_kg"] = max(audit["cumulative_kg"], abs(cumulative))
        values.append(dict(probes, kg=mass))
    audit["supply_mismatch_s"] = [i/hz for i, row in enumerate(values) if row["p.s"] != REST]
    audit["interpolation_gap_pa"] = max(
        abs(row["p.s"]-blended_pressure(case["knots"], i/hz))
        for i, row in enumerate(values))
    supply = [row["q.p0.s"] for row in values]
    audit["failed"] = [k for k, limit in AUDIT.items() if audit[k] > limit]
    if min(supply) >= -1e-8 or max(supply) <= 1e-8:
        audit["failed"].append("reversal")
    return values, audit


def peaks(signal, exact):
    error = max(abs(a-b) for a, b in zip(signal, exact, strict=True))
    scale = max(abs(b-exact[0]) for b in exact)
    if scale == 0:
        raise ValueError("zero analytical excursion")
    beyond = max(0., max(signal)-max(exact), min(exact)-min(signal))
    return dict(absolute=error, relative=error/scale, overshoot=beyond/scale)


def analytical(case, values, hz):
    mapping = projection(case)
    exact = [project(mapping, reference(case, i/hz)) for i in range(len(values))]
    fixed = {"p.s", "kg", f"q.{case['network']['edges'][-1]['id']}.t"}
    result = {}
    failed = []
    for key in sorted(mapping.keys() - fixed):
        metrics = peaks([v[key] for v in values], [e[key] for e in exact])
        result[key] = metrics
        if max(metrics["relative"], metrics["overshoot"]) > 0.05:
            failed.append(key)
    mass = max(abs(v["kg"]-e["kg"]) for v, e in zip(values, exact, strict=True))
    if mass > 0.001:
        failed.append("kg")
    return dict(probes=result, kg=mass, failed=failed)


def structure(case, values, single):
    mapping = projection(case)
    maxima = dict.fromkeys(mapping, 0.)
    for observed, base in zip(values, single, strict=True):
        for key, expected in project(mapping, base).items():
            maxima[key] = max(maxima[key], abs(observed[key]-expected))
    failed = [k for k, v in maxima.items() if v > GAP[k.split(".")[0]]]
    return dict(maxima=maxima, failed=failed)


def refinement(coarse, fine_common):
    def errors(report):
        return dict({k: p["absolute"] for k, p in report["probes"].items()}, kg=report["kg"])

    before, after = errors(coarse), errors(fine_common)
    return dict(fine_common=after, failed=[k for k in before if after[k] >= before[k]])


def score(cases, runs):
    observed = {}
    for run in runs:
        key = run["id"], run["hz"]
        if (key in observed or key[0] not in cases
                or type(key[1]) is not int or key[1] not in GRIDS):
            raise ValueError(f"duplicate or unknown run {key}")
        observed[key] = run
    if len(observed) != len(cases)*len(GRIDS):
        raise ValueError("missing runs")

    traces = {}
    report = {}
    passed = True
    for name, case in cases.items():
        assessments = report[name] = {}
        for hz in GRIDS:
            run = observed[name, hz]
            if "error" in run:
                if set(run) != {"id", "hz", "error"} or not isinstance(run["error"], str):
                    raise ValueError("malformed interruption")
                assessments[hz] = {"error": run["error"]}
                passed = False
                continue
            trace, audit = checked_trace(case, run)
            traces[name, hz] = trace
            accuracy = analytical(case, trace, hz)
            assessments[hz] = dict(audit=audit, analytical=accuracy)
            if audit["failed"] or accuracy["failed"]:
                passed = False
        if all((name, hz) in traces for hz in GRIDS):
            compared = refinement(assessments[16]["analytical"],
                                  analytical(case, traces[name, 32][::2], 16))
            assessments["refinement"] = compared
            if compared["failed"]:
                passed = False
        else:
            assessments["refinement"] = None

    for name, case in cases.items():
        single = name.split("-")[0] + "-single"
        if name == single:
            continue
        for hz in GRIDS:
            result = None
            if (name, hz) in traces and (single, hz) in traces:
                result = structure(case, traces[name, hz], traces[single, hz])
            report[name][hz]["structure"] = result
            if result is None or result["failed"]:
                passed = False
    return dict(passed=passed, cases=report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", nargs="?", type=Path, default=HERE / "trace.log.gz")
    args = parser.parse_args()
    verdict = score(inputs(), records(args.path))
    print(json.dumps(verdict, indent=2, allow_nan=False))
    raise SystemExit(0 if verdict["passed"] else 1)
