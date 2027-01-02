"""Audit the fixed-budget plans and compare all accepted endpoints at 32 Hz."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from waves105 import audit as previous
from precision80.score import require

RESERVED = ("delta", "bowtie")
ARMS = "CDEPQ"


def inputs():
    cases = previous.inputs()
    for name in previous.RESERVED:
        del cases[name]
    data = (HERE / "reserved.jsonl").read_bytes()
    require(hashlib.sha256(data).hexdigest() ==
            "dbb5ec957c671da432fccb4f475dd54e5ff268d355e1405f72066d7df9bfb731",
            "changed reserved inputs")
    for line, name in zip(data.splitlines(), RESERVED, strict=True):
        case = json.loads(line, object_pairs_hook=previous.score.unique)
        require(case["id"] == name and name not in cases, "wrong case")
        cases[name] = case
    return cases


def work(plan):
    return plan["steps"] * plan["cells"]


def verify_trials(case, trials):
    """Independently assess the feasible dates, mesh, floor and mode rates."""
    gamma = 2 - math.sqrt(2)
    lengths = [e["length_m"] for e in case["network"]["edges"]]
    require(len(trials) == 4 and trials[-1] == {"Err": "Steps"}, "missing 64 Hz refusal")
    for hz, trial in zip((8, 16, 32), trials[:-1], strict=True):
        cap = gamma * 400 / hz / (1 + 1e-6)
        cells = [math.ceil(x/cap) for x in lengths]
        floor = max(x/n/400/gamma for x, n in zip(lengths, cells))
        require(trial.keys() == {"Ok"}, "unexpected refusal")
        plan = trial["Ok"]
        require(plan["grid"] == {"max_cell_length_m": cap, "step_s": 1/hz}
                and plan["cells"] == sum(cells) <= 1024
                and all((k["time_s"] * hz) % 1 == 0 for k in case["conditions"])
                and plan["steps"] == 10*hz <= 320 and .001 <= 1/hz and floor < 1/hz
                and math.isclose(floor, plan["floor_s"], rel_tol=1e-14), "candidate geometry")
        modes = dict(previous.rates(lengths, cells, hz))
        worst = plan["worst"]
        rate = modes[worst["pipe"], worst["frequency_hz"]]
        maximum = max(map(abs, modes.values()))
        require(abs(abs(rate)-maximum) < 1e-12
                and abs(rate.imag-worst["lag_rad_s"]) < 1e-12
                and abs(rate.real+worst["attenuation_per_s"]) < 1e-12
                and abs(maximum-worst["error_per_s"]) < 1e-12, "invalid mode")
        yield maximum, work(plan), plan


def selection(candidates, budget):
    return min((c for c in candidates if c[1] <= budget), key=lambda c: c[:2])[2]


def evaluate(case, row, plan):
    trace = row["trace"]
    hz = plan["steps"] // 10
    require(row["grid"] == plan["grid"] and row["assessment"] == plan
            and trace["hz"] == hz and trace["id"] == case["id"]
            and trace["method"] == "tr_bdf2" and type(trace["factors"]) is int
            and trace["factors"] >= 0, "plan or trace mismatch")
    mass = {k: trace[k] for k in ("step_kg", "cumulative_kg")}
    require(not previous.score.assess(mass, dict.fromkeys(mass, 1e-7)), "mass defect")
    rows = trace["rows"]
    dense = list(previous.expand(rows, hz))
    result = dict(plan=plan, cell_steps=work(plan), factors=trace["factors"], **mass,
                  primary=previous.score.loop.score(case, dense, 32))
    if case["id"] in RESERVED or case["id"] == "tree-0-pulse":
        exact = previous.score.loop.reference(case, 32)
        if case["id"] in RESERVED:
            result["front"] = previous.front(rows, exact, hz)
        else:
            p_ref, t_ref = min((p["n4"]+3e6, i/32) for i, (p, _, _) in enumerate(exact))
            p_min, t_min = min((p["n4"], t) for t, p, _, _ in rows)
            result["dip"] = dict(ref_pa=p_ref, ref_s=t_ref, sample_pa=p_min,
                                 sample_s=t_min, gap_mbar=(p_min-p_ref)/100)
    result["strict_pass"] = result["primary"]["passed"] and (
        "front" not in result or result["front"]["status"] == "pass")
    return result


def audit(lines):
    cases = inputs()
    report = {name: {} for name in cases}
    for line in lines:
        _, tag, data = line.partition("W110 ")
        if not tag:
            continue
        row = json.loads(data, object_pairs_hook=previous.score.unique)
        name, arm = row["id"], row["arm"]
        require(name in cases and arm in set(ARMS) and arm not in report[name],
                "unknown or duplicate run")
        report[name][arm] = row
    require(all(g.keys() == set(ARMS) for g in report.values()), "missing run")
    for name, group in report.items():
        case = cases[name]
        plans = {a: previous.grid(case, group[a]) for a in "CDE"}
        trials = group["C"]["trials"]
        require(all(r["trials"] == trials for r in group.values()), "changed trials")
        candidates = list(verify_trials(case, trials))
        for a, b in ("PD", "QE"):
            plans[a] = selection(candidates, work(plans[b]))
        report[name] = {a: evaluate(case, group[a], plans[a]) for a in ARMS}
        report[name]["trials"] = trials
    return report


def improved(case):
    return (case["P"]["cell_steps"] < case["D"]["cell_steps"]
            and all(b < a for a, b in zip(previous.errors(case["D"]),
                                          previous.errors(case["P"]))))


def summary(report):
    for names in ([k for k in report if k not in RESERVED], RESERVED):
        group = [report[k] for k in names]
        print("Cases", len(group), names[0], "through", names[-1],
              "primary improvements", sum(map(improved, group)))
        for a in ARMS:
            runs = [c[a] for c in group]
            values = [r["primary"] for r in runs]
            modes = [r["plan"]["worst"] for r in runs]
            lag = [10_000*m["lag_rad_s"]/(math.tau*m["frequency_hz"]) for m in modes]
            loss = [-100*math.expm1(-10*m["attenuation_per_s"]) for m in modes]
            print(a, "limiting Hz", sorted({m["frequency_hz"] for m in modes}),
                  "lag ms", min(lag), max(lag), "loss %", min(loss), max(loss))
            print(a, "Hz", sorted({r["plan"]["steps"]//10 for r in runs}),
                  "max Pa, kg/s, kg", *map(max, zip(*(previous.errors(r) for r in runs))),
                  "relative", max(v["relative"] for v in values),
                  "overshoot", max(v["overshoot"] for v in values),
                  "signals failed", sum(len(v["failed"]) for v in values),
                  "of", sum(v["signals"] for v in values),
                  "inventory failed", sum(v["inventory_kg"] > .001 for v in values),
                  "passes", sum(r["strict_pass"] for r in runs),
                  "cell-steps", sum(r["cell_steps"] for r in runs))
        for a, b in ("DP", "CP", "EQ"):
            print(a+b, "lower, equal, higher Pa, kg/s, kg", previous.changes(group, a+b),
                  "equal work", sum(c[a]["cell_steps"] == c[b]["cell_steps"] for c in group),
                  "equal mode score", sum(c[a]["plan"]["worst"]["error_per_s"] ==
                                          c[b]["plan"]["worst"]["error_per_s"] for c in group),
                  "passes lost", [n for n in names if report[n][a]["strict_pass"]
                                  and not report[n][b]["strict_pass"]],
                  "gained", [n for n in names if report[n][b]["strict_pass"]
                             and not report[n][a]["strict_pass"]])
    for a in ARMS:
        print(a, "tree-0-pulse", report["tree-0-pulse"][a]["dip"])
        for name in RESERVED:
            r = report[name][a]
            print(a, name, previous.errors(r), r["strict_pass"], r["front"])
    runs = [c[a] for c in report.values() for a in ARMS]
    print("Maximum step, cumulative defects", *(max(r[k] for r in runs)
                                               for k in ("step_kg", "cumulative_kg")))
    print("Factorizations", sum(r["factors"] for r in runs))
    print("Primary counterexamples", [k for k, c in report.items() if not improved(c)])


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
    sys.exit(int(not all(improved(c) and c["P"]["strict_pass"] and c["Q"]["strict_pass"]
                         for c in report.values())))
