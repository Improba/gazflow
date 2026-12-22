"""Compare les pièces scientifiques historiques à celles du moteur intégré."""
from hashlib import file_digest, sha256
from itertools import zip_longest
import json
from pathlib import Path
import sys


FILES = {
    "day1": "day1",
    "truth": "truth",
    "estimate": "estimate",
    "hold": "plans",
    "quarter": "plans",
    "actual_hold": "actual",
    "actual_quarter": "actual",
}
COMMON = {"day1", "truth", "actual_hold", "actual_quarter"}
VOLATILE = {"initial": {"elapsed_s"}, "complete": {"runtime_s", "peak_kib"}}
TIMINGS = {"init_s", "integration_s", "reference_s"}


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def as_json(path):
    return json.loads(path.read_bytes())


def stable_report(report):
    return {
        **report,
        "executions": {key: {k: v for k, v in run.items() if k not in TIMINGS}
                       for key, run in report["executions"].items()},
    }


def stable_log_row(line):
    row = json.loads(line)
    if row["event"] == "sample":
        return line
    return {k: v for k, v in row.items() if k not in VOLATILE.get(row["event"], set())}


def compare_logs(old_path, new_path):
    old_hash, new_hash = sha256(), sha256()
    first_difference = None
    with old_path.open("rb") as old, new_path.open("rb") as new:
        for line_num, (a, b) in enumerate(zip_longest(old, new), 1):
            if a is not None:
                old_hash.update(a)
            if b is not None:
                new_hash.update(b)
            if first_difference is None and a != b:
                if a is None or b is None or stable_log_row(a) != stable_log_row(b):
                    first_difference = line_num
    return {
        "identical_scientific_content": first_difference is None,
        "first_difference_line": first_difference,
        "historical_sha256": old_hash.hexdigest(),
        "replay_sha256": new_hash.hexdigest(),
    }


def compare_campaign(work, name):
    history = work / f"replan49{name}"
    replay = work / "rejeu50" / name
    report_file = Path(f"verification/rapport_{name}.json")
    old_report, new_report = as_json(history / report_file), as_json(replay / report_file)
    logs = {}
    stable_old = stable_report(old_report)
    stable_new = stable_report(new_report)
    for key, folder in FILES.items():
        path = Path(folder) / (key + ".jsonl")
        reused = name == "f" and key in COMMON
        old, new = (work / "replan49e", replay.parent / "e") if reused else (history, replay)
        logs[key] = compare_logs(old / path, new / path)
        logs[key]["same_samples_sha256"] = (
            old_report["executions"][key]["samples_sha256"]
            == new_report["executions"][key]["samples_sha256"]
        )
    assets = ["estimate/mesures.json", "estimate/h24.json", "choice.json"]
    if name == "e":
        assets += ["day1/h18.json", "truth/actual.json"]
    archives = {
        path: {"historical_sha256": digest(history / path),
               "replay_sha256": digest(replay / path)} for path in assets
    }
    return {
        "validated": new_report["validated"],
        "same_report_except_timings": stable_old == stable_new,
        "identical_archives": all(d["historical_sha256"] == d["replay_sha256"]
                                  for d in archives.values()),
        "identical_logs_except_telemetry": all(d["identical_scientific_content"]
                                               and d["same_samples_sha256"]
                                               for d in logs.values()),
        "report_differences": [k for k in sorted(stable_old.keys() | stable_new.keys())
                               if stable_old.get(k) != stable_new.get(k)],
        "archives": archives,
        "logs": logs,
    }


if __name__ == "__main__":
    root = Path(sys.argv[1])
    campaigns = {name: compare_campaign(root, name) for name in ("e", "f")}
    print(json.dumps(campaigns, indent=2, allow_nan=False))
    sys.exit(not all(
        all(result[k] for k in ("validated", "same_report_except_timings", "identical_archives",
                                "identical_logs_except_telemetry"))
        for result in campaigns.values()
    ))
