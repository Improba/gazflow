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
from measure_d14 import SETTINGS, SHARED_KEYS, campaign_workers, require, resources

ARMS = {"default": 300, "embedded": 300, "coarse": 150, "fine": 75}


def time_limits(maximum):
    require(type(maximum) is int and maximum in (300, 900, 1800, 3600),
            "Unsupported adaptive ceiling")
    return dict(ARMS, default=maximum, embedded=maximum)


def settings(name, budget, maximum=300):
    env = dict(SETTINGS, GAZFLOW_D14_OUTPUT_EVERY="3600", GAZFLOW_D14_ON_DEMAND="0",
               GAZFLOW_D14_WORKERS=str(budget), RAYON_NUM_THREADS="1",
               GAZFLOW_D14_MAX_STEP=str(time_limits(maximum)[name]),
               GAZFLOW_D14_ADAPTIVE="1" if name in ("default", "embedded") else "0")
    if name == "embedded":
        env["GAZFLOW_D14_ESTIMATOR"] = "embedded"
    return env


def run(binary, host, destination, maximum=300):
    container = resources()
    allocation = dict(host=host, container=container, dedicated=False)
    if "mode" in host or "GAZFLOW_CPU_SHARE" in os.environ:
        allocation["shared_environment"] = {k: os.environ[k] for k in SHARED_KEYS if k in os.environ}
    budget = campaign_workers(allocation)
    build = sha256(binary.read_bytes()).hexdigest()
    destination.mkdir()

    def verify():
        require(resources() == container and sha256(binary.read_bytes()).hexdigest() == build,
                "CPU or binary changed during the comparison")

    for name in time_limits(maximum):
        verify()
        dump = destination / (name + ".samples.json")
        env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
        config = settings(name, budget, maximum)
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
        meta = dict(**allocation, binary=build, config=config, adaptive_max_s=maximum,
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
    parser.add_argument("--adaptive-max", type=int, default=300, choices=(300, 900, 1800, 3600))
    args = parser.parse_args()
    run(args.binary, json.loads(args.host.read_text()), args.destination, args.adaptive_max)
