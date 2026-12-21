"""Measure complete CLI processes separately from the numerical D14 bench."""
from hashlib import sha256
import json
from pathlib import Path
import statistics
import subprocess
import sys
import time

CASES = ("r001", "r1", "r5", "r10")
HOURS = list(range(3600, 86401, 3600))


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def require(test, why):
    if not test:
        raise ValueError(why)


def read(path):
    return json.loads(path.read_text())


def run(engine, directory, mode):
    require(mode in ("pressure_table", "direct"), "Unknown EOS mode")
    home = directory / mode
    home.mkdir()
    for case in CASES:
        input_file = directory / f"gaslib135-{case}-1800-15.json"
        data = read(input_file)
        if mode == "pressure_table":
            data["request"]["gerg_isothermal_table"] = True
        source = home / f"{case}.json"
        source.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")
        times = []
        first = None
        for index in range(4 if mode == "pressure_table" else 1):
            result = home / f"{case}-{index}.json"
            with result.open("xb") as stream:
                start = time.perf_counter()
                subprocess.run([engine, "run", source], stdout=stream, check=True, timeout=360)
                elapsed = time.perf_counter() - start
            output = read(result)
            study = output["result"]
            require(output["network_sha256"] == data["network_sha256"]
                    and study["model_stamp"]["eos_evaluation"] == mode
                    and study["status"] == "converged"
                    and [r["time_s"] for r in study["accepted_steps"]] == HOURS, "Invalid trajectory")
            study.pop("run_id")
            if index:
                require(study == first, "Non-reproducible calculation")
            first = study
            times.append(elapsed)
            print(case, mode, index, elapsed, flush=True)
        meta = dict(binary=digest(engine), input_sha256=digest(source), seconds=times,
                    median_s=statistics.median(times[1:] or times), accepted=first["accepted_step_count"],
                    minimum=first["summary"]["node_pressure_limits"]["minimum"],
                    violations=first["summary"]["node_pressure_limits"]["violated_steps"])
        (home / f"{case}-times.json").write_text(json.dumps(meta, indent=2))


def review(directory):
    for case in CASES:
        record = {"case": case}
        pair = []
        for mode in ("direct", "pressure_table"):
            home = directory / mode
            record[mode] = read(home / f"{case}-times.json")
            pair.append(read(home / f"{case}-0.json")["result"])
        require(record["direct"]["binary"] == record["pressure_table"]["binary"], "Different engine")
        direct, table = pair
        original = read(directory / "direct" / f"{case}.json")
        variant = read(directory / "pressure_table" / f"{case}.json")
        require(variant["request"].pop("gerg_isothermal_table") is True and original == variant,
                "Non-equivalent studies")
        errors = {}
        for a, b in zip(direct["accepted_steps"], table["accepted_steps"], strict=True):
            require(a["time_s"] == b["time_s"], "Different sample time")
            for key in ("pressure_pa_abs", "inlet_mass_flow_kg_s", "outlet_mass_flow_kg_s", "linepack_kg"):
                x, y = a[key], b[key]
                if isinstance(x, dict):
                    require(x.keys() == y.keys(), "Different observation locations")
                    gap = max(abs(x[node] - y[node]) for node in x)
                else:
                    gap = abs(x - y)
                errors[key] = max(errors.get(key, 0), gap)
        yield dict(**record, hourly_max_abs=errors)


if __name__ == "__main__":
    if len(sys.argv) == 2:
        print(json.dumps(list(review(Path(sys.argv[1]))), indent=2, allow_nan=False))
    else:
        run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3])
