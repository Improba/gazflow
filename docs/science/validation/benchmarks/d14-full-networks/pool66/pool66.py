"""Comparer deux points d'entrée dans le même groupe Rayon sur la journée D14."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from paires59 import SETTINGS, inspect_run, metrics, require

BASE = json.loads((HERE.parent / "paires60.json").read_bytes())
TARGET = BASE["comparisons"]["isothermal/embedded"]["identity"]
ARMS = ("main", "pool")
ENV = dict(SETTINGS, GAZFLOW_D14_PIPE_STORAGE="isothermal", GAZFLOW_D14_ESTIMATOR="embedded")


def schedule(count):
    require(count > 0, "Aucune paire demandée")
    for pair in range(count + 1):
        for caller in ARMS if pair % 2 == 0 else reversed(ARMS):
            yield pair, caller


def measure(binary, pair, caller):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
    env.update(ENV, GAZFLOW_D14_CALLER=caller)
    executable = sha256(binary.read_bytes()).hexdigest()
    with tempfile.TemporaryFile() as output:
        start = time.monotonic()
        with subprocess.Popen([str(binary.resolve()), "--bench"], stdout=output, env=env) as proc:
            _, status, usage = os.wait4(proc.pid, 0)
            proc.returncode = os.waitstatus_to_exitcode(status)
            elapsed = time.monotonic() - start
        output.seek(0)
        record = json.load(output)
    return dict(pair=pair, caller=caller, binary_sha256=executable, record=record,
                returncode=proc.returncode, elapsed_s=elapsed,
                cpu_s=usage.ru_utime + usage.ru_stime, peak_rss_kib=usage.ru_maxrss)


def launch(binary, log, count):
    for pair, caller in schedule(count):
        row = measure(binary, pair, caller)
        log.write(json.dumps(row, allow_nan=False) + "\n")
        log.flush()
        print(pair, caller, row["record"].get("duration_ms"), "ms", flush=True)
        yield row


def analyze(rows, count):
    contract = None
    samples = {name: [] for name in ARMS}
    workers = []
    for (pair, caller), row in zip(schedule(count), rows, strict=True):
        require((pair, caller) == (row["pair"], row["caller"]), "Ordre D14 modifié")
        key = ("isothermal", "embedded", pair, "default")
        current, identity, cost = inspect_run(dict(row, key=key), key, check_default=True)
        inputs, binary = current
        worker = identity["proof"].pop("worker_index")
        require(worker is None if caller == "main" else type(worker) is int and worker in (0, 1),
                "Fil d'appel différent du bras prévu")
        if caller == "pool":
            workers.append(worker)
        if contract is None:
            contract = current
        require(current == contract, "Changement de binaire ou de données")
        require(all(inputs[k] == v for k, v in BASE["inputs"].items()), "Entrées du lot 60 modifiées")
        require(identity == TARGET, "Trajectoire, bilan ou diagnostic différent du lot 60")
        if pair:
            samples[caller].append(cost)
    report = dict(performance_qualified=False, binary_sha256=binary,
                  settings=ENV, inputs=BASE["inputs"], identity=TARGET,
                  pairs=count, warmup_pairs=1, first_measured_order=ARMS[::-1],
                  pool_worker_including_warmup=workers)
    for name, runs in samples.items():
        report[name] = {field: metrics([r[field] for r in runs]) for field in runs[0]}
        report[name]["under_2_s"] = sum(r["duration_ms"] < 2000 for r in runs)
    for field in ("duration_ms", "cpu_s"):
        main, pool = (report[name][field]["values"] for name in ARMS)
        changes = [100 * (y / x - 1) for x, y in zip(main, pool, strict=True)]
        stats = metrics(changes)
        stats["faster_pairs"] = sum(v < 0 for v in changes)
        stats["median_by_first"] = {
            name: metrics(changes[i::2])["median"] for i, name in enumerate(reversed(ARMS))
            if changes[i::2]
        }
        report[field + "_paired_change_percent"] = stats
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, nargs="?")
    parser.add_argument("folder", type=Path)
    parser.add_argument("--pairs", type=int, default=20)
    args = parser.parse_args()
    log = args.folder / "pool66.jsonl"
    if args.binary:
        args.folder.mkdir(parents=True, exist_ok=True)
        with log.open("x") as stream:
            report = analyze(launch(args.binary, stream, args.pairs), args.pairs)
    else:
        report = analyze(map(json.loads, log.read_text().splitlines()), args.pairs)
    (args.folder / "pool66.json").write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
