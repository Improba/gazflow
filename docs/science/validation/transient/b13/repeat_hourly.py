"""Repeat the two adaptive arms after an independently audited hourly D14 run."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time

from audit import d14
from run_d14 import SHARED_KEYS, require, resources, settings
from measure_d14 import campaign_workers, positive


def pairs():
    for index in range(21):
        for name in (("default", "embedded") if index % 2 else ("embedded", "default")):
            yield index, name


def summarize(rows, digests):
    require([(r["pair"], r["arm"]) for r in rows] == list(pairs()), "Incomplete or reordered pairs")
    for row in rows:
        require(row["sha256"] == digests[row["arm"]] and abs(row["balance"]) <= .001,
                "Trajectory or mass changed")
        require(positive(row["ms"]) and positive(row["wall"]) and row["ms"] <= 1000 * row["wall"],
                "Invalid timing")
    result = {}
    for arm in ("default", "embedded"):
        result[arm] = {}
        for key, threshold in (("ms", 2000), ("wall", 2)):
            values = sorted(r[key] for r in rows if r["pair"] and r["arm"] == arm)
            result[arm][key] = dict(median=statistics.median(values), p95=values[18],
                                    maximum=max(values), below=sum(v < threshold for v in values))
    return result


def repeat(folder, binary, journal):
    audit = d14(folder, 3600)
    require(audit["passed"], "Numerical comparison failed")
    meta = {name: json.loads((folder / (name + ".meta.json")).read_bytes())
            for name in ("default", "embedded")}
    digests = {name: m["samples_sha256"] for name, m in meta.items()}
    if not binary:
        return summarize([json.loads(line) for line in journal.read_text().splitlines()], digests)
    rows = []
    with journal.open("x") as stream, tempfile.TemporaryDirectory() as work:
        for index, name in pairs():
            m = meta[name]
            require(resources() == m["container"] and sha256(binary.read_bytes()).hexdigest() == m["binary"],
                    "Changed resources or binary")
            require(m.get("shared_environment") == {k: os.environ[k] for k in SHARED_KEYS if k in os.environ},
                    "Repeat in the original shared environment")
            sample = Path(work) / f"{index}-{name}.json"
            env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
            env.update(settings(name, campaign_workers(m), 3600), GAZFLOW_D14_DUMP=str(sample))
            start = time.monotonic()
            job = subprocess.run([str(binary.resolve()), "--bench"], env=env, stdout=subprocess.PIPE)
            elapsed = time.monotonic() - start
            record = json.loads(job.stdout)
            detail = record["detail"]
            require((job.returncode, record["outcome"]) == ((0, "within_budget")
                    if record["duration_ms"] < 2000 else (1, "over_budget"))
                    and detail["accepted_steps"] == 24 and detail["rejected_steps"] == 0
                    and record["input_hashes"] == audit["input_hashes"]
                    and record["rayon_threads"] == 1, "Invalid repeat")
            row = dict(pair=index, arm=name, wall=elapsed, ms=record["duration_ms"],
                       sha256=sha256(sample.read_bytes()).hexdigest(), balance=detail["linepack_balance_error_kg"])
            print(json.dumps(row, allow_nan=False), file=stream, flush=True)
            require(row["sha256"] == digests[name], "Trajectory changed")
            rows.append(row)
    return summarize(rows, digests)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("journal", type=Path)
    parser.add_argument("--binary", type=Path, help="Omit to recheck the existing journal")
    args = parser.parse_args()
    print(json.dumps(repeat(args.folder, args.binary, args.journal), indent=2))
