"""GasLib-135 S3 sous Linux. Une chauffe puis vingt paires alternées par estimateur."""

import argparse
from hashlib import sha256
import json
import math
import os
from pathlib import Path
from statistics import median
import subprocess
import tempfile
import time

from newton57 import ESTIMATORS, FIELDS, inspect_run, require

ARMS = ("reference", "candidate")
PAIRS = 20
ENV = dict(GAZFLOW_D14_DATASET="GasLib-135", GAZFLOW_D14_STUDY="transient",
           GAZFLOW_D14_SCENARIO="published", GAZFLOW_D14_PIPE_STORAGE="thermal_relaxation",
           GAZFLOW_D14_ADAPTIVE="1", GAZFLOW_D14_MAX_STEP="300", GAZFLOW_D14_WORKERS="2",
           RAYON_NUM_THREADS="2", OMP_NUM_THREADS="1", MKL_NUM_THREADS="1", OPENBLAS_NUM_THREADS="1")


def schedule():
    for estimator in ESTIMATORS:
        for pair in range(PAIRS + 1):
            for arm in ARMS if pair % 2 == 0 else reversed(ARMS):
                yield estimator, pair, arm


def measure(binary, key):
    estimator, _, arm = key
    env = {k: v for k, v in os.environ.items() if not k.startswith("GAZFLOW_D14_")}
    env.update(ENV, GAZFLOW_D14_ESTIMATOR=estimator, GAZFLOW_D14_NEWTON=arm)
    meta = dict(profile="release", binary_sha256=sha256(binary.read_bytes()).hexdigest(),
                estimator=estimator, max_seconds=300, pipe_storage="thermal_relaxation", newton=arm)
    with tempfile.TemporaryFile() as output:
        start = time.monotonic()
        with subprocess.Popen([str(binary.resolve()), "--bench"], stdout=output, env=env) as proc:
            _, status, usage = os.wait4(proc.pid, 0)
            proc.returncode = os.waitstatus_to_exitcode(status)
            meta.update(elapsed_s=time.monotonic() - start, cpu_s=usage.ru_utime + usage.ru_stime,
                        peak_rss_kib=usage.ru_maxrss)
            output.seek(0)
            record = json.load(output)
    require((proc.returncode, record["outcome"]) in {(0, "within_budget"), (1, "over_budget")},
            "Code de sortie incohérent")
    return dict(key=key, meta=meta, record=record, loadavg=os.getloadavg())


def metrics(values):
    return dict(median=median(values), p95=sorted(values)[math.ceil(.95 * len(values)) - 1],
                maximum=max(values), values=values)


def analyze(rows):
    contract, identities, counts, samples = None, {}, {}, {}
    for key, row in zip(schedule(), rows, strict=True):
        estimator, pair, arm = key
        require(tuple(row["key"]) == key, "Ordre des paires incohérent")
        inputs, s = inspect_run(row["record"], row["meta"], str(key), arm, estimator, 300)
        if contract is None:
            contract = (inputs, s["binary_sha256"])
        require(contract == (inputs, s["binary_sha256"]), "Changement d’entrées ou de binaire")
        proof = {k: s[k] for k in (*FIELDS, "samples_sha256", "gerg_evaluations")}
        proof["linear_solves"] = s["calls_ns"]["linear_solve"][0]
        require(identities.setdefault(estimator, proof) == proof, f"{key} résultats ou travail différents")
        calls = {k: v[0] for k, v in s["calls_ns"].items()}
        require(counts.setdefault(estimator, {}).setdefault(arm, calls) == calls,
                f"{key} compteurs instables")
        if pair:
            samples.setdefault((estimator, arm), []).append(s)
    inputs, binary = contract
    result = dict(performance_qualified=False, binary_sha256=binary, settings=ENV,
                  inputs={k: inputs[k] for k in ("input_hashes", "network_hash", "conditions_hash")},
                  pairs=PAIRS, warmup_pairs=1, first_measured_order=ARMS[::-1], comparisons={})
    for e in ESTIMATORS:
        group = dict(identity=identities[e], calls=counts[e])
        for arm in ARMS:
            group[arm] = {k: metrics([r[k] for r in samples[e, arm]])
                          for k in ("duration_ms", "cpu_s", "elapsed_s", "peak_rss_kib")}
        for field in ("duration_ms", "cpu_s"):
            changes = [100 * (b[field] / a[field] - 1)
                       for a, b in zip(samples[e, ARMS[0]], samples[e, ARMS[1]], strict=True)]
            group[field + "_paired_change_percent"] = metrics(changes)
        result["comparisons"][e] = group
    return result


def launch(binary, log):
    for key in schedule():
        row = measure(binary, key)
        log.write(json.dumps(row, allow_nan=False) + "\n")
        log.flush()
        print(*key, row["record"]["duration_ms"], "ms", flush=True)
        yield row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, nargs="?")
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    journal = args.folder / "paires57.jsonl"
    if args.binary:
        with journal.open("x") as log:
            report = analyze(launch(args.binary, log))
    else:
        report = analyze(map(json.loads, journal.read_text().splitlines()))
    (args.folder / "paires57.json").write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
