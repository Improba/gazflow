"""Single serial four-arm GasLib-135 campaign. Keep every dump outside the repo."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "benchmarks/d14-full-networks"))
from measure_d14 import SETTINGS, require, resources, workers

ARMS = {"default": 300, "embedded": 300, "coarse": 150, "fine": 75}


def settings(name, budget):
    env = dict(SETTINGS, GAZFLOW_D14_OUTPUT_EVERY="3600", GAZFLOW_D14_ON_DEMAND="0",
               GAZFLOW_D14_WORKERS=str(budget), RAYON_NUM_THREADS="1",
               GAZFLOW_D14_MAX_STEP=str(ARMS[name]),
               GAZFLOW_D14_ADAPTIVE="1" if name in ("default", "embedded") else "0")
    if name == "embedded":
        env["GAZFLOW_D14_ESTIMATOR"] = "embedded"
    return env


def run(binary, host, destination):
    container = resources()
    budget = workers(host, container)
    build = sha256(binary.read_bytes()).hexdigest()
    destination.mkdir()

    def verify():
        require(resources() == container and sha256(binary.read_bytes()).hexdigest() == build,
                "CPU or binary changed during the comparison")

    for name in ARMS:
        verify()
        dump = destination / (name + ".samples.json")
        env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
        config = settings(name, budget)
        env.update(config, GAZFLOW_D14_DUMP=str(dump))
        output = destination / (name + ".json")
        with output.open("xb") as stream:
            start = time.monotonic()
            with subprocess.Popen([str(binary.resolve()), "--bench"], stdout=stream, env=env) as proc:
                _, status, usage = os.wait4(proc.pid, 0)
                elapsed = time.monotonic() - start
                proc.returncode = os.waitstatus_to_exitcode(status)
        verify()
        record = json.loads(output.read_bytes())
        meta = dict(host=host, container=container, binary=build, config=config,
                    record_sha256=sha256(output.read_bytes()).hexdigest(),
                    samples_sha256=sha256(dump.read_bytes()).hexdigest() if dump.exists() else None,
                    status=proc.returncode, elapsed_s=elapsed, peak_rss_kib=usage.ru_maxrss,
                    cpu_s=usage.ru_utime + usage.ru_stime)
        (destination / (name + ".meta.json")).write_text(json.dumps(meta, allow_nan=False))
        print(name, record["outcome"], record.get("duration_ms"), flush=True)
        require((proc.returncode, record["outcome"]) in {(0, "within_budget"), (1, "over_budget")}
                and dump.exists(), f"Study {name} incomplete, see {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--host", type=Path, required=True)
    args = parser.parse_args()
    run(args.binary, json.loads(args.host.read_text()), args.destination)
