"""Audit the fixed TR-BDF2 refinement matrix from a Rust log. Standard library only."""
import argparse
import cmath
import hashlib
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent), str(HERE.parent / "generated78")]
from generated78 import score
from precision80.score import crossings, require

H = .99 * (2 - math.sqrt(2)) * 400 / 8
ARMS = {"A": (8, H), "B": (8, H/2), "C": (16, H/2),
        "D": (16, H/4), "E": (32, H/4)}
REFUSALS = {"A16": (16, H), "C32": (32, H/2)}
TRANSFER = ("fork", "bridge")
RESERVED = ("twin", "wheel")


def inputs():
    cases = score.inputs()
    for path, digest, names in [
        (HERE.parent / "waves100" / "transfer.jsonl",
         "8592027bde010332628bca9ac948258d8e04dc896e7f6599b2b8171f8f5ecb0b", TRANSFER),
        (HERE / "reserved.jsonl",
         "385531f1a49f1d04327424f511be9935141e5265e0bc45b5fb17c57f5776b6d7", RESERVED),
    ]:
        data = path.read_bytes()
        require(hashlib.sha256(data).hexdigest() == digest, "changed input")
        for line, name in zip(data.splitlines(), names, strict=True):
            case = json.loads(line, object_pairs_hook=score.unique)
            require(name == case["id"] and name not in cases, "wrong case")
            cases[name] = case
    return {k: score.explicit_leaves(v) for k, v in cases.items()}


def rates(lengths, cells, hz):
    """Check the Rust screen by complex arithmetic as in validation 82."""
    a = 1 - math.sqrt(2)/2
    for i, (length, count) in enumerate(zip(lengths, cells, strict=True)):
        dx = length/count
        for f in (.25, .5, 1, 2):
            x = 2*400/(hz*dx)*math.tan(math.pi*f*dx/400)
            r = (1-1j*(1-2*a)*x)/(1+1j*a*x)**2
            yield (i, f), hz*cmath.log(r) + 1j*math.tau*f


def grid(case, row):
    arm = row["arm"]
    hz, cap = (ARMS | REFUSALS)[arm]
    expected = {"step_s": 1/hz, "max_cell_length_m": cap}
    require(row["grid"] == expected, "different grid")
    lengths = [e["length_m"] for e in case["network"]["edges"]]
    cells = [math.ceil(x/cap) for x in lengths]
    floors = [x/n/400/(2-math.sqrt(2)) for x, n in zip(lengths, cells)]
    require(sum(cells) <= 1024 and 10*hz <= 320, "work exceeded")
    if arm in REFUSALS:
        require("trace" not in row and "assessment" not in row, "forbidden run")
        reason = row["refusal"]["InverseCourant"]
        pipe = reason["pipe"]
        require(0 <= pipe < len(cells) and all(t < 1/hz for t in floors[:pipe])
                and floors[pipe] >= 1/hz
                and math.isclose(floors[pipe], reason["floor_s"], rel_tol=1e-14), "wrong refusal")
        return row["refusal"]
    plan = row["assessment"]
    require("refusal" not in row and plan["grid"] == expected
            and plan["cells"] == sum(cells) and plan["steps"] == 10*hz
            and max(floors) < 1/hz and math.isclose(max(floors), plan["floor_s"], rel_tol=1e-14),
            "different mesh, calendar or floor")
    modes = dict(rates(lengths, cells, hz))
    worst = plan["worst"]
    limit = modes[worst["pipe"], worst["frequency_hz"]]
    require(abs(max(map(abs, modes.values())) - abs(limit)) < 1e-12
            and abs(worst["lag_rad_s"] - limit.imag) < 1e-12
            and abs(worst["attenuation_per_s"] + limit.real) < 1e-12
            and abs(worst["error_per_s"] - abs(limit)) < 1e-12, "invalid mode")
    return plan


def expand(rows, hz):
    """The 32 Hz comparison includes every native sample unmodified."""
    require(len(rows) == 10*hz+1 and all(r[0] == i/hz for i, r in enumerate(rows)),
            "incomplete calendar")
    for left, right in zip(rows, rows[1:]):
        yield left
        t, p, q, m = left
        _, pp, qq, mm = right
        stride = 32//hz
        for i in range(1, stride):
            def mix(x, y):
                return x + (y-x)*(i/stride)
            yield (t+i/32, {n: mix(x, pp[n]) for n, x in p.items()},
                   {e: [mix(x, y) for x, y in zip(pair, qq[e], strict=True)]
                    for e, pair in q.items()}, mix(m, mm))
    yield rows[-1]


def front(rows, exact, hz):
    window = ((1.25, 2., 1.625),)
    ref = [p["n1"] for p, _, _ in exact]
    check, = crossings(ref, ref, 1, windows=window)
    require(check["status"] == "pass" and abs(check["width_error_s"]) < 1e-12
            and abs(check["phase_s"]) < 1e-12, "invalid reference front")
    values = [p["n1"]-3e6 for _, p, _, _ in rows]
    result, = crossings(values, ref, 32//hz, windows=window)
    return result


def fixed_pressure(case, rows):
    """Preserve strict failures. Attribute differences only by exact replay of lerp."""
    dates = [k["time_s"] for k in case["conditions"]]
    fixed = case["conditions"][0]["pressure_pa_abs"]
    failures = []
    for t, p, _, _ in rows:
        for node, target in fixed.items():
            if p[node] == target:
                continue
            left, right = next((a, b) for a, b in zip(dates, dates[1:]) if a < t < b)
            w = (t-left)/(right-left)
            require(p[node] == (1-w)*target + w*target, "unexplained pressure error")
            failures.append(dict(node=node, time_s=t, difference_pa=p[node]-target))
    return failures


def evaluate(case, row):
    plan = grid(case, row)
    if row["arm"] in REFUSALS:
        return plan
    trace = row["trace"]
    name = case["id"]
    hz = ARMS[row["arm"]][0]
    require(trace["id"] == name and trace["hz"] == hz and trace["method"] == "tr_bdf2"
            and type(trace["factors"]) is int and trace["factors"] >= 0, "wrong trace")
    require(not score.assess({k: trace[k] for k in ("step_kg", "cumulative_kg")},
                             {"step_kg": 1e-7, "cumulative_kg": 1e-7}), "mass defect")
    rows = trace["rows"]
    failures = fixed_pressure(case, rows)
    # The strict delay scorer cannot read records with moving pressure sources.
    # In a diagnostic copy only, restore the imposed values it excludes from
    # free-signal scoring. Do not edit the trajectory or infer a corrected solve.
    samples = rows
    if failures:
        fixed = case["conditions"][0]["pressure_pa_abs"]
        samples = [(t, p | fixed, q, m) for t, p, q, m in rows]
    dense = list(expand(samples, hz))
    result = {k: trace[k] for k in ("factors", "step_kg", "cumulative_kg")}
    result.update(plan=plan, fixed_pressure_failures=failures,
                  primary=score.loop.score(case, dense, 32),
                  secondary=score.loop.score(case, dense[::4], 8))
    if name in RESERVED:
        result["front"] = front(rows, score.loop.reference(case, 32), hz)
    result["strict_pass"] = not failures and result["primary"]["passed"] and (
        "front" not in result or result["front"]["status"] == "pass")
    if name == "tree-0-pulse":
        exact = score.loop.reference(case, 32)
        ref, t_ref = min((p["n4"]+3e6, i/32) for i, (p, _, _) in enumerate(exact))
        p_min, t_min = min((p["n4"], t) for t, p, _, _ in rows)
        result["dip"] = dict(ref_pa=ref, ref_s=t_ref, sample_pa=p_min, sample_s=t_min,
                             gap_mbar=(p_min-ref)/100)
    return result


def audit(lines):
    cases = inputs()
    report = {name: {} for name in cases}
    for line in lines:
        _, tag, data = line.partition("W105 ")
        if not tag:
            continue
        row = json.loads(data, object_pairs_hook=score.unique)
        name, arm = row["id"], row["arm"]
        require(name in cases and arm in ARMS.keys() | REFUSALS.keys()
                and arm not in report[name], "unknown or duplicate run")
        report[name][arm] = evaluate(cases[name], row)
    require(all(g.keys() == ARMS.keys() | REFUSALS.keys() for g in report.values()),
            "missing run or refusal")
    return report


def errors(result):
    item = result["primary"]
    return item["maximum"]["Pa"], item["maximum"]["kg/s"], item["inventory_kg"]


def changes(group, pair):
    a, b = pair
    counts = [[0, 0, 0] for _ in range(3)]
    for case in group:
        for column, x, y in zip(counts, errors(case[a]), errors(case[b])):
            column[1 + (y > x) - (y < x)] += 1
    return counts


def mass_interpolation(exact):
    """Separate diagnostic with perfect endpoints, outside the registered screens."""
    mass = [m for _, _, m in exact]
    gaps = {}
    for hz in (8, 16):
        step = 32//hz
        gaps[hz] = max(abs((mass[i] + mass[i+step])/2 - mass[i+step//2])
                       for i in range(0, len(mass)-1, step))
    return gaps


def interpolation_control(cases):
    control = [mass_interpolation(score.loop.reference(case, 32)) for case in cases.values()]
    for hz in (8, 16):
        print("Exact inventory interpolation", hz, "Hz, max kg", max(c[hz] for c in control),
              "above 1 g", sum(c[hz] > .001 for c in control),
              "forced failures", sum(c[hz] > .002 for c in control))


def summary(report):
    print("Strict fixed-pressure failures block transfer. Any affected traces show "
          "diagnostic free-signal and inventory errors only." if any(
              c[a]["fixed_pressure_failures"] for c in report.values() for a in ARMS)
          else "All imposed pressures match.")
    for arm in ARMS:
        plans = [c[arm]["plan"] for c in report.values()]
        work = sum(p["cells"]*p["steps"] for p in plans)
        modes = [p["worst"] for p in plans]
        lag = [10_000*m["lag_rad_s"]/(math.tau*m["frequency_hz"]) for m in modes]
        loss = [-100*math.expm1(-10*m["attenuation_per_s"]) for m in modes]
        print(arm, "cell-steps", work, "limiting Hz", {m["frequency_hz"] for m in modes},
              "lag ms", min(lag), max(lag), "loss %", min(loss), max(loss))
    for names in ([k for k in report if k not in TRANSFER + RESERVED], TRANSFER, RESERVED):
        group = [report[k] for k in names]
        print("Cases", len(group), names[0], "through", names[-1])
        for arm in ARMS:
            runs = [c[arm] for c in group]
            values = [r["primary"] for r in runs]
            print(arm, "max Pa, kg/s, kg", *map(max, zip(*(errors(r) for r in runs))),
                  "relative", max(v["relative"] for v in values),
                  "overshoot", max(v["overshoot"] for v in values),
                  "signals failed", sum(len(v["failed"]) for v in values),
                  "of", sum(v["signals"] for v in values),
                  "inventory failed", sum(v["inventory_kg"] > .001 for v in values),
                  "strict passes", sum(r["strict_pass"] for r in runs),
                  "fixed pressure failures", sum(len(r["fixed_pressure_failures"]) for r in runs),
                  "cell-steps", sum(r["plan"]["cells"]*r["plan"]["steps"] for r in runs))
        for pair in ("AB", "CD", "BC", "DE", "AC", "CE"):
            print(pair, "decrease, tie, increase for Pa, kg/s, kg", changes(group, pair))
    for arm in ARMS:
        print(arm, "tree-0-pulse", report["tree-0-pulse"][arm]["dip"])
        for name in TRANSFER + RESERVED:
            r = report[name][arm]
            print(arm, name, errors(r), r["strict_pass"], r.get("front"))
    runs = [c[a] for c in report.values() for a in ARMS]
    print("Maximum step, cumulative defects", *(max(r[k] for r in runs)
                                               for k in ("step_kg", "cumulative_kg")))
    print("Factorizations", sum(r["factors"] for r in runs))
    print("8 Hz passed and 32 Hz failed", sum(r["secondary"]["passed"]
                                              and not r["primary"]["passed"] for r in runs))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    with args.log.open() as stream:
        report = audit(stream)
    if args.json:
        print(json.dumps(report, allow_nan=False, sort_keys=True))
    else:
        summary(report)
        interpolation_control(inputs())
    passed = all(c["E"]["strict_pass"] for c in report.values())
    eligible = all(not v["fixed_pressure_failures"] for c in report.values() for v in (c[a] for a in "ACE"))
    reduced = all(changes(list(report.values()), pair) == [[len(report), 0, 0]]*3
                  for pair in ("AC", "CE"))
    sys.exit(int(not (passed and eligible and reduced)))
