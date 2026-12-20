"""Audit Yamal snapshots, the restart alignment and four complete GazFlow series."""
import argparse
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
from statistics import fmean
from urllib.request import urlopen


HERE = Path(__file__).resolve().parent
REVISION = "3b638762e4b43992e4df5ce744aaa87f14221080"
URL = f"https://raw.githubusercontent.com/kaarthiksundar/GasTranSim.jl/{REVISION}/"
P, Q = "pressure_pa_abs", "mass_flow_kg_s"
LIMITS = {P: 10000, Q: 2}
RUNS = [(1, 20), (1, 10), (1, 5), (2, 5)]


def require(test, message):
    if not test:
        raise ValueError(message)


def source_path(name):
    if name.startswith("yamal-europe-snapshot-"):
        return "examples/output/solution/" + name
    if name == "data_utils.jl":
        return "src/io/data_utils.jl"
    if name == "yamal-europe-runs.jl":
        return "examples/" + name
    return "examples/data/yamal-europe/" + name


def verified(folder, fetch):
    expected = {}
    for pair in (HERE / "sources.sha256").read_text().splitlines():
        digest, name = pair.split()
        require(Path(name).name == name and name not in expected, "Invalid manifest")
        expected[name] = digest
    require(len(expected) == 66, "Incomplete corpus")
    raw = {}
    for name, digest in expected.items():
        path = folder / name
        if not path.exists() and fetch:
            folder.mkdir(parents=True, exist_ok=True)
            with urlopen(URL + source_path(name), timeout=30) as reply:
                content = reply.read(1000000)
            require(sha256(content).hexdigest() == digest, f"Changed upstream file {name}")
            with path.open("xb") as target:
                target.write(content)
        content = path.read_bytes()
        require(sha256(content).hexdigest() == digest, f"Changed input {name}")
        if name.endswith(".json"):
            raw[name] = json.loads(content)
    return raw, expected["yamal-europe-snapshot-0.json"]


def finite(x):
    return type(x) in (float, int) and isfinite(x)


def validate(samples, index):
    require(len(samples) == 59, "Missing output")
    for n, s in enumerate(samples, 2):
        require(s["time_s"] == 1440 * n, "Unexpected instant")
        for field in (P, Q):
            require(len(s[field]) == 122 and all(finite(v) for v in s[field]), "Invalid profile")
        require(min(s[P]) > 0 and abs(s[P][0] - 8.4e6) < 1e-4, "Unexpected pressure boundary")
        time = s["time_s"]
        expected = 400 + min(200, max(0, min(time - 21600, 57600 - time) / 18))
        tolerance = .028 if index == "published" else 1e-6
        require(abs(s[Q][-1] - expected) < tolerance, "Unexpected flow boundary")


def reference(raw):
    samples = []
    for i in range(60):
        item = raw[f"yamal-europe-snapshot-{i}.json"]
        time = (i + 1) * 1440
        require(abs(item["time"] - time) < 1e-3, "Snapshot not aligned")
        s = {"time_s": time}
        for source, field in (("initial_pipe_pressure", P), ("initial_pipe_flow", Q)):
            profile = item[source]["1"]
            require(len(profile["distance"]) == 122 and all(
                abs(x - j * 122000 / 121) < 1e-6 for j, x in enumerate(profile["distance"])
            ), "Coordinates changed")
            s[field] = profile["value"]
        for node, endpoint in (("1", 0), ("2", -1)):
            require(abs(item["initial_nodal_pressure"][node] - s[P][endpoint]) < 1e-4,
                    "Inconsistent pressure at junction")
        samples.append(s)
    validate(samples[1:], "published")
    return samples[1:]


def difference(left, right, factor=1):
    result = {}
    for field in LIMITS:
        errors = [(abs(x - y), a["time_s"], i) for a, b in zip(left, right, strict=True)
                  for i, (x, y) in enumerate(zip(a[field], b[field], strict=True))]
        require(len(errors) == 7198, "Unexpected number of comparison points")
        peak, time, point = max(errors)
        result[field] = dict(n=len(errors), mae=fmean(x for x, _, _ in errors), maximum=peak,
                             time_s=time, point=point, distance_m=point * 122000 / 121,
                             within=peak <= factor * LIMITS[field])
    result["within"] = all(result[k]["within"] for k in LIMITS)
    return result


def compare(runs, observed, source):
    checks, profiles = [], []
    for row, (stride, step) in zip(runs, RUNS, strict=True):
        require(row["restart_sha256"] == source and (row["stride"], row["dt_s"]) == (stride, step),
                "Restart, grid or order changed")
        meta = {k: v for k, v in row.items() if k != "samples"}
        require(finite(meta["duration_s"]) and meta["duration_s"] > 0, "Invalid timing")
        require(finite(meta["max_balance_kg"]) and meta["max_balance_kg"] >= 0, "Invalid balance")
        if "error" in row:
            meta["passed"] = False
        else:
            samples = row["samples"]
            validate(samples, "gazflow")
            delta = difference(samples, observed)
            meta["vs_gastransim"] = delta
            meta["passed"] = (row["accepted_steps"] == 84960 // step and row["rejected_steps"] == 0
                              and row["max_balance_kg"] < .001 and delta["within"])
        checks.append(meta)
        profiles.append(row.get("samples"))
    results = {"source": REVISION, "runs": checks}
    for key, i, j in [("time", 1, 2), ("space", 2, 3)]:
        results[key] = (difference(profiles[i], profiles[j], .25)
                        if profiles[i] and profiles[j] else {"within": False})
    results["passed"] = (all(c["passed"] for c in checks) and results["time"]["within"]
                         and results["space"]["within"])
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("--fetch", action="store_true")
    parser.add_argument("--runs", type=Path)
    args = parser.parse_args()
    files, restart = verified(args.cache, args.fetch)
    truth = reference(files)
    if args.runs:
        report = compare([json.loads(s) for s in args.runs.read_text().splitlines()], truth, restart)
        print(json.dumps(report, allow_nan=False, indent=2))
        raise SystemExit(0 if report["passed"] else 1)
