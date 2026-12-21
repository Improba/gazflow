"""Rebuild and execute the serial GasLib-135 campaign on the current engine."""
from hashlib import file_digest
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent
PLAN = json.loads((ROOT / "plan.json").read_text())
BINARY = ROOT / "bench"


def read(path):
    return json.loads(path.read_text())


def write(path, data):
    with path.open("x") as stream:
        json.dump(data, stream, indent=2, allow_nan=False)
        stream.write("\n")


def checksum(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def require(test, reason):
    if not test:
        raise ValueError(reason)


def extract():
    rows = [json.loads(line) for line in (ROOT / "build.jsonl").read_text().splitlines()]
    artifacts = [row for row in rows if row.get("reason") == "compiler-artifact"]
    bench, = [row for row in artifacts if row["target"]["name"] == "d14_full_networks"
              and row.get("executable")]
    engine_names = ("gazflow_core", "gazflow_io")
    fresh = {row["target"]["name"]: row["fresh"] for row in artifacts
             if row["target"]["name"] in engine_names}
    require(set(fresh) == set(engine_names) and not any(fresh.values()) and not bench["fresh"]
            and "nlp-ipopt" in bench["features"] and "d14-timings" not in bench["features"],
            "Expected compilation of the engine and overlaid bench")
    shutil.copyfile(bench["executable"], BINARY)
    BINARY.chmod(0o755)
    write(ROOT / "build.json", {
        "revision": PLAN["revision"], "back_tree": PLAN["back_tree"],
        "binary_sha256": checksum(BINARY), "overlay_sha256": checksum(ROOT / "d14-proof.rs"),
        "bench_fresh": bench["fresh"], "engine_fresh": fresh,
        "rustc": subprocess.check_output(["rustc", "-Vv"], text=True).strip(),
    })


def sequence():
    for ramp, factor in PLAN["ramp_order"].items():
        yield ramp, factor, "ref150", "coarse", 150, 60
        yield ramp, factor, "ref75", "fine", 75, 60
        main = [("a1800", 1800, 15)]
        arms = main + [("a300", 300, 60)] if ramp == "r001" else main
        for index in range(PLAN["adaptive_warmups"] + PLAN["adaptive_timed_attempts"]):
            cycle = "warmup" if index == 0 else f"run{index}"
            for label, top, floor in reversed(arms) if index % 2 else arms:
                yield ramp, factor, f"{label}-{cycle}", "default", top, floor


def settings_for(factor, arm, top, floor):
    from run_d14 import settings

    return dict(settings(arm, 2, top if arm == "default" else 300),
                RAYON_NUM_THREADS="2", GAZFLOW_D14_RAMP_FACTOR=factor,
                GAZFLOW_D14_MIN_STEP=str(floor))


def measure(destination, case, allocation, build_hash):
    from measure_d14 import resources

    ramp, factor, label, arm, top, floor = case
    folder = destination / ramp / label
    folder.mkdir(parents=True)
    require(resources() == allocation["container"] and checksum(BINARY) == build_hash,
            "CPU or binary changed before run")
    dump = folder / "samples.json"
    stderr = folder / "stderr.log"
    output = folder / "record.json"
    config = settings_for(factor, arm, top, floor)
    env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
    env.update(config, GAZFLOW_D14_DUMP=str(dump))
    with output.open("xb") as stream, stderr.open("xb") as error_stream:
        start = time.monotonic()
        with subprocess.Popen([str(BINARY), "--bench"], stdout=stream, stderr=error_stream, env=env) as proc:
            _, status, usage = os.wait4(proc.pid, 0)
            elapsed = time.monotonic() - start
            proc.returncode = os.waitstatus_to_exitcode(status)
    write(folder / "meta.json", dict(
        **allocation, binary=build_hash, config=config, case=list(case),
        record_sha256=checksum(output), stderr_sha256=checksum(stderr),
        samples_sha256=checksum(dump) if dump.exists() else None,
        status=proc.returncode, elapsed_s=elapsed, peak_rss_kib=usage.ru_maxrss,
        cpu_s=usage.ru_utime + usage.ru_stime,
    ))
    require(resources() == allocation["container"] and checksum(BINARY) == build_hash,
            "CPU or binary changed during run")
    try:
        record = read(output)
    except ValueError:
        record = {}
    print(f"{ramp}/{label}: {record.get('outcome', 'invalid_record')}, "
          f"{record.get('duration_ms')} ms, {elapsed:.3f} s process", flush=True)


def run():
    from measure_d14 import SHARED_KEYS, campaign_workers, resources

    host = read(ROOT / "host.json")
    container = resources()
    allocation = dict(host=host, container=container, dedicated=False,
                      shared_environment={k: os.environ[k] for k in SHARED_KEYS})
    require(campaign_workers(allocation) == 2 and min(container["quotas"]) == 2
            and container["cores"] == host["cores"], "Expected two shared CPUs without pinning")
    build_hash = read(ROOT / "build.json")["binary_sha256"]
    destination = ROOT / "runs"
    destination.mkdir()
    for case in sequence():
        measure(destination, case, allocation, build_hash)


if __name__ == "__main__":
    {"extract": extract, "run": run}[sys.argv[1]]()
