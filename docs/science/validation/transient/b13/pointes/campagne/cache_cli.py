"""Reproduce the exact-state cache comparison on the original GasLib-135 requests."""
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import sys
import time

HERE = Path(__file__).parent
CASES = [("direct", c) for c in ("r001", "r1", "r5", "r10")] + [("pressure_table", "r001")]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def canonical(output):
    data = json.loads(output)
    if data["result"]["status"] != "converged":
        raise ValueError("Trajectoire incomplète")
    del data["result"]["run_id"]
    return json.dumps(data, sort_keys=True, allow_nan=False).encode()


def run(binary, earlier, out):
    out.mkdir()
    original = {entry["case"]: entry for entry in json.loads((HERE / "cli.json").read_bytes())}
    results = {}
    for mode, case in CASES:
        ref = original[case][mode]
        source = earlier / mode / f"{case}.json"
        name = f"{mode}-{case}"
        if digest(source.read_bytes()) != ref["input_sha256"]:
            raise ValueError(f"{name}, entrée différente")
        expected = canonical((earlier / mode / f"{case}-0.json").read_bytes())
        times = []
        for i in range(3 if name == "direct-r001" else 1):
            result = out / f"{name}-{i}.json"
            with result.open("xb") as stream:
                start = time.perf_counter()
                subprocess.run([binary, "run", source], stdout=stream, check=True, timeout=360)
                times.append(time.perf_counter() - start)
            if canonical(result.read_bytes()) != expected:
                raise ValueError(f"{name}, écart au passage {i + 1}")
        results[name] = dict(seconds=times, median_s=statistics.median(times),
                             original_s=ref["median_s"], input_sha256=ref["input_sha256"],
                             output_sha256=digest(expected), binary=digest(binary.read_bytes()))
    return results


def check(report):
    baseline = {entry["case"]: entry for entry in json.loads((HERE / "cli.json").read_bytes())}
    if set(report) != {f"{m}-{c}" for m, c in CASES} or len({v["binary"] for v in report.values()}) != 1:
        raise ValueError("Cas ou exécutables incohérents")
    for mode, case in CASES:
        entry = report[f"{mode}-{case}"]
        ref = baseline[case][mode]
        if (entry["input_sha256"] != ref["input_sha256"] or entry["original_s"] != ref["median_s"]
                or len(entry["seconds"]) != (3 if mode == "direct" and case == "r001" else 1)
                or not all(0 < value <= 360 for value in entry["seconds"])
                or entry["median_s"] != statistics.median(entry["seconds"])
                or any(len(bytes.fromhex(entry[k])) != 32 for k in ("output_sha256", "binary"))):
            raise ValueError(f"{mode}-{case}, relevé incohérent")


if __name__ == "__main__":
    if len(sys.argv) == 1:
        check(json.loads((HERE / "cache-cli.json").read_bytes()))
    else:
        measurements = run(*map(Path, sys.argv[1:]))
        check(measurements)
        print(json.dumps(measurements, indent=2))
