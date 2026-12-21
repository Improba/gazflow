"""Measure wall time, including SQLite commits and JSON, on local temporary storage."""
import json
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile
from time import perf_counter_ns


def invoke(binary, request, journal, stop=None):
    command = [binary, "replay-shift", request, journal]
    if stop is not None:
        command.append(str(stop))
    t0 = perf_counter_ns()
    report = subprocess.check_output(command)
    elapsed = (perf_counter_ns() - t0) / 1e6
    return json.loads(report), elapsed


def run(binary, request):
    series = {key: [] for key in ("fresh_ms", "resume_ms", "restore_ms", "bytes")}
    for iteration in range(6):
        with tempfile.TemporaryDirectory() as tmp:
            journal = Path(tmp) / "resume.sqlite"
            baseline, fresh = invoke(binary, request, Path(tmp) / "fresh.sqlite")
            prefix, _ = invoke(binary, request, journal, 24)
            result, resume = invoke(binary, request, journal)
            repeat, restore = invoke(binary, request, journal)
            if (result["restored_actions"] != 24 or result["cycles"] != 30
                    or prefix["receipts"] != result["receipts"][:12]
                    or repeat != dict(result, restored_actions=62)
                    or len(result["receipts"]) != 30):
                raise ValueError("Reprise incomplète")
            for r, b in zip(result["receipts"], baseline["receipts"], strict=True):
                if dict(r, record_sha256=None) != dict(b, record_sha256=None):
                    raise ValueError("Décision différente entre les deux simulations")
            if iteration:
                series["fresh_ms"].append(fresh)
                series["resume_ms"].append(resume)
                series["restore_ms"].append(restore)
                series["bytes"].append(journal.stat().st_size)
    return {k: dict(values=v, median=median(v)) for k, v in series.items()}


if __name__ == "__main__":
    print(json.dumps(run(Path(sys.argv[1]), Path(sys.argv[2])), indent=2))
