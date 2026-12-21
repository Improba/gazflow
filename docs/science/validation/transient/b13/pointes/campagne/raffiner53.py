"""Contrôle à 53 bar abs et +10 %, avec le même moteur et les mêmes sollicitations."""
from pathlib import Path
import json
import subprocess
import sys
import time
from mesurer_cli import HOURS, digest, read, require


def execute(root, engine):
    source = root / "r10-53.json"
    baseline = read(root / "r10-53-out.json")["result"]
    baseline.pop("run_id")
    for case in ("warm", "a", "b", "c", "150", "75"):
        data = read(source)
        fixed = case.isdigit()
        if fixed:
            step = data["request"]["solver_options"]["step_control"]
            step.update(adaptive=False, max_seconds=int(case))
        study = root / f"study-{case}.json"
        with study.open("x") as out:
            json.dump(data, out)
        output = root / f"test-{case}.json"
        with output.open("xb") as out:
            start = time.perf_counter()
            subprocess.run([engine, "run", study], stdout=out, check=True, timeout=360)
            elapsed = time.perf_counter() - start
        r = read(output)["result"]
        r.pop("run_id")
        require(r["status"] == "converged" and r["last_accepted_time_s"] == 86400, case)
        if fixed:
            require([v["time_s"] for v in r["accepted_steps"]] == list(range(int(case), 86401, int(case))), case)
        else:
            require(r == baseline, case)
        info = dict(seconds=elapsed, binary=digest(engine), input_sha256=digest(study))
        (root / f"time-{case}.json").write_text(json.dumps(info))
        print(case, elapsed, r["accepted_step_count"], flush=True)


def analyse(root):
    records = {case: read(root / f"time-{case}.json") for case in ("warm", "a", "b", "c", "150", "75")}
    require(len({v["binary"] for v in records.values()}) == 1, "Exécutables différents")
    common = {}
    for case in ("75", "150", "a"):
        r = read(root / f"test-{case}.json")["result"]
        s = r["summary"]
        rows = [v for v in r["accepted_steps"] if v["time_s"] in HOURS]
        require([v["time_s"] for v in rows] == HOURS, "Grille horaire incomplète")
        if case == "75":
            reference = rows
            stock = s["accepted"]["linepack_kg"]["min"]["value"]
        delta = {}
        for k in ("pressure_pa_abs", "inlet_mass_flow_kg_s", "outlet_mass_flow_kg_s", "linepack_kg"):
            def gap(x, y):
                if isinstance(x, dict):
                    require(x.keys() == y.keys(), k)
                    return max(abs(x[n] - y[n]) for n in x)
                return abs(x - y)
            delta[k] = max(gap(x[k], y[k]) for x, y in zip(rows, reference, strict=True))
        common[case] = dict(hourly_max_abs_vs75=delta, limits=s["node_pressure_limits"],
                            minimum_stock_difference_kg=s["accepted"]["linepack_kg"]["min"]["value"]-stock,
                            balance_kg=s["residual"]["signed_kg"], steps=s["accepted_steps"])
    return dict(records=records, comparison=common)


if __name__ == "__main__":
    root = Path(sys.argv[1])
    if len(sys.argv) > 2:
        execute(root, Path(sys.argv[2]).resolve())
    else:
        print(json.dumps(analyse(root), indent=2, allow_nan=False))
