"""Rejouer les quatre journées en ordre croisé et auditer les sorties sous Linux."""
import argparse
from hashlib import sha256
import json
from math import isfinite
import os
from pathlib import Path
import resource
from statistics import median
import subprocess
import sys
import threading
import time

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "echelle40"
PILOT = HERE.parent / "pilotage42"
sys.path.insert(0, str(PILOT))
from stocks import read, compare
from bilan import analyse

ORDER = (2, 4, 4, 2)


def cpu():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


def measure(command, workers, log):
    env = dict(os.environ, RAYON_NUM_THREADS=str(workers), OMP_NUM_THREADS="1",
               OPENBLAS_NUM_THREADS="1", MKL_NUM_THREADS="1")
    stop = threading.Event()
    counts = set()

    def observe():
        tasks = Path(f"/proc/{child.pid}/task")
        while not stop.wait(0.5):
            try:
                counts.add(len(list(tasks.iterdir())))
            except FileNotFoundError:
                return

    with log.open("xb") as stream:
        before = cpu()
        start = time.perf_counter_ns()
        with subprocess.Popen(command, stdout=stream, stderr=subprocess.STDOUT, env=env) as child:
            monitor = threading.Thread(target=observe)
            monitor.start()
            status = child.wait()
            wall = (time.perf_counter_ns() - start) / 1e9
            consumed = cpu() - before
            stop.set()
            monitor.join()
        if status:
            raise subprocess.CalledProcessError(status, command)
    return dict(workers=workers, observed_peak_tasks=max(counts, default=0),
                wall_s=wall, cpu_s=consumed)


def audit(path, corpus):
    doc = read(path)
    target = read(PILOT / "stocks.json")
    if compare(doc) != target:
        raise ValueError(f"{path} écart à la trajectoire de référence")
    report = analyse(corpus, doc, read(PILOT / "commandes.json"), compensated=True)
    if not report["pressure_mass_and_coverage"] or report["recomputed_over_1e_7"]:
        raise ValueError(f"{path} incohérence de pression, couverture ou masse")
    return dict(stationary_s=doc["elapsed_s"], day_s=doc["day"]["elapsed_s"],
                peak_rss_kib=doc["day"]["peak_rss_kib"],
                normalized_sha256=target["normalized_sha256"],
                **{k: report[k] for k in (
                    "observed_steps", "last_s", "steps_outside_pressure",
                    "original_high_nodes", "original_below_minimum_1",
                    "recomputed_max_balance_kg", "recomputed_final_balance_kg",
                    "stock_change_kg")})


def summary(rows):
    if tuple(row["workers"] for row in rows) != ORDER:
        raise ValueError("Ordre de passage incorrect")
    for row in rows:
        if row["observed_peak_tasks"] != row["workers"] + 1:
            raise ValueError("Nombre de tâches Linux inattendu")
        if any(not isfinite(row[k]) or row[k] <= 0
               for k in ("wall_s", "cpu_s", "stationary_s", "day_s", "peak_rss_kib")):
            raise ValueError("Mesure invalide")
        if row["stationary_s"] + row["day_s"] > row["wall_s"]:
            raise ValueError("Durée de commande incohérente")
    result = {}
    for n in sorted(set(ORDER)):
        times = [r["wall_s"] for r in rows if r["workers"] == n]
        result[str(n)] = dict(median_wall_s=median(times), max_wall_s=max(times),
                              all_under_300_s=max(times) < 300)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("amorce", type=Path)
    parser.add_argument("sortie", type=Path)
    parser.add_argument("--corpus", type=Path, default=Path("dat"))
    parser.add_argument("--relire", action="store_true")
    args = parser.parse_args()
    out = args.sortie
    stamp = dict(binary_sha256=sha256(args.exe.read_bytes()).hexdigest(),
                 seed_sha256=sha256(args.amorce.read_bytes()).hexdigest())
    if not args.relire:
        out.mkdir()
    rows = []
    for index, n in enumerate(ORDER, 1):
        dest = out / f"{index}.json"
        record = out / f"{index}-temps.json"
        if not args.relire:
            cmd = [args.exe.resolve(), BASE / "commandes.json", args.amorce, dest,
                   BASE / "bornes.json", "jour", PILOT / "commandes.json"]
            timing = measure(cmd, n, out / f"{index}.log")
            record.write_text(json.dumps(dict(**stamp, timing=timing), allow_nan=False))
        data = read(record)
        if any(data.get(k) != v for k, v in stamp.items()):
            raise ValueError("Binaire ou amorce différents")
        rows.append(dict(**data["timing"], **audit(dest, args.corpus)))
        print(index, n, rows[-1]["wall_s"], file=sys.stderr, flush=True)
    print(json.dumps(dict(**stamp, runs=rows, summary=summary(rows)), indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
