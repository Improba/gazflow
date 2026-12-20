"""Report a paired pressure ablation on both ramps. Never updates the D02 verdict."""
import argparse
import json
from pathlib import Path

import audit as a
from conditional import MODES


def groups(t):
    yield "common"
    if 21600 < t and t - 1440 < 25200:
        yield "up"
    if 54000 < t and t - 1440 < 57600:
        yield "down"


def score(rows, protected, samples):
    paired = [i for i in range(1,60) if all(protected[i][m] for m in a.METHODS)]
    a.require(len(rows) == len(paired) == 56, "missing common dates")
    methods = MODES + a.METHODS
    errors = {g:{m:{k:[] for k in a.TARGETS} for m in methods} for g in ("common","up","down")}
    for i, row in zip(paired, rows, strict=True):
        a.require(row["time_s"] == samples[i]["time_s"] and row["alarm"] == protected[i]["alarm"],
                  "unaligned data")
        for group in groups(row["time_s"]):
            for m in methods:
                values = row[m] if m in MODES else protected[i][m]["targets"]
                for k in a.TARGETS:
                    x, r = values[k]
                    errors[group][m][k].append((x - a.reading(samples[i],k), r))
    report = {g:{m:{k:a.summary(pairs) for k,pairs in target.items()} for m,target in group.items()}
              for g,group in errors.items()}
    for g in ("up","down"):
        for key in a.TARGETS:
            new = report[g]["combined"][key]
            a.require(new["n"] == 3, "missing ramp samples")
            new["beats_both"] = all(new["mae"] < report[g][m][key]["mae"] for m in ("flow","raw"))
    report["pressure_gain"] = all(report[g]["combined"][k]["beats_both"]
                                  for g in ("up","down") for k in a.TARGETS if k[0] == "q")
    gate = a.PROTOCOL["decision"]
    report["within_limits"] = all(t["maximum"] <= gate["max_error"][k[0]]
                                  and t["coverage"] >= gate["min_coverage"]
                                  for k,t in report["common"]["combined"].items())
    return report


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("folder", type=Path)
    cli.add_argument("original", type=Path)
    cli.add_argument("checksum")
    cli.add_argument("--reference", type=Path, default=a.HERE.parents[1]/"transient"/"yamal")
    args = cli.parse_args()
    path = args.folder/"conditional.jsonl"
    a.require(a.digest(path) == args.checksum, "conditional output changed")
    a.require(a.commitment(args.folder) == json.loads((a.HERE/"verdict.json").read_bytes())["seal"],
              "protected experiment changed")
    data = a.corpus(args.original, args.reference)
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    result = score(rows, a.checked(args.folder), data)
    print(json.dumps(result, indent=2, allow_nan=False, sort_keys=True))
    raise SystemExit(0 if result["pressure_gain"] and result["within_limits"] else 1)
