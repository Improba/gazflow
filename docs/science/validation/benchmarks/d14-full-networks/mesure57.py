"""One isolated process per D14 measurement (Linux, release, environment in newton57.md)."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import resource
import subprocess
import sys
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stem", type=Path)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    env = os.environ.copy()
    meta = dict(profile="release", binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest(),
                estimator=env["GAZFLOW_D14_ESTIMATOR"], max_seconds=int(env["GAZFLOW_D14_MAX_STEP"]),
                pipe_storage=env["GAZFLOW_D14_PIPE_STORAGE"], newton=env["GAZFLOW_D14_NEWTON"])
    stem = str(args.stem)
    env["GAZFLOW_D14_DUMP"] = stem + "-dump.json"
    start = time.monotonic()
    with open(stem + ".json", "wb") as out:
        proc = subprocess.run([str(args.binary.resolve()), "--bench"], stdout=out, env=env)
    stat = resource.getrusage(resource.RUSAGE_CHILDREN)
    meta.update(peak_rss_kib=stat.ru_maxrss, elapsed_s=time.monotonic() - start,
                cpu_s=stat.ru_utime + stat.ru_stime)
    meta.update(record_sha256=hashlib.sha256(Path(stem + ".json").read_bytes()).hexdigest(),
                dump_sha256=hashlib.sha256(Path(env["GAZFLOW_D14_DUMP"]).read_bytes()).hexdigest())
    Path(stem + "-meta.json").write_text(json.dumps(meta, indent=2) + "\n")
    record = json.loads(Path(stem + ".json").read_bytes())
    # Exit 1 also signals a valid measurement above the wall-clock target.
    if (proc.returncode not in (0, 1) or record.get("detail", {}).get("simulated_seconds") != 86400
            or not Path(env["GAZFLOW_D14_DUMP"]).is_file()):
        sys.exit("mesure incomplète")
    print(args.stem.name, record["duration_ms"], "ms", stat.ru_maxrss, "Kio")


if __name__ == "__main__":
    main()
