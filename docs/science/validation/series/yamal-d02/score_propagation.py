"""One post-opening diagnostic against the sealed D02 baseline, unchanged limits."""
import argparse
import json
from math import isfinite
from pathlib import Path
from statistics import fmean

import audit as a
from score_conditional import groups


def assess(predictions, protected, samples):
    a.require(len(predictions) == len(protected) == len(samples) == 60, "incomplete run")
    refusals = []
    errors = {k:{} for k in a.TARGETS}
    held = {}
    last = None
    worst = 0.
    rank = []
    gaps_ok, alarms_ok = True, True
    for i, (row, old, sample) in enumerate(zip(predictions, protected, samples, strict=True)):
        a.require(row["time_s"] == sample["time_s"] and row["uncertain"] is True,
                  "time or label")
        alarms_ok &= row["alarm"] == (a.FAULT["sensor"] if i in a.BIAS else None)
        diagnostic = row["diagnostics"]
        worst = max(worst, abs(diagnostic["balance_kg"]))
        if "gram_det_over_trace2" in diagnostic:
            rank.append(diagnostic["gram_det_over_trace2"])
        if row["targets"] is None:
            refusals.append(i)
        else:
            gaps_ok &= row["pressure_age_s"] == (1440 if i in a.PROTOCOL["missing_p"] else 0)
            a.require(set(row["targets"]) == set(a.TARGETS), "missing target")
            for k, (v, r) in row["targets"].items():
                a.require(all(type(x) in (float,int) and isfinite(x) and x > 0 for x in (v,r)),
                          "invalid prediction")
                errors[k][i] = (v-a.reading(sample,k), r)
            if last is not None and old["snapshot"] and old["window"]:
                held[i] = last
        if old["snapshot"]:
            last = old["snapshot"]["targets"]
    gate = a.PROTOCOL["decision"]
    gaps_ok &= refusals == a.PROTOCOL["refusals"]["window"]
    result = dict(refusals=refusals, gaps_ok=gaps_ok, alarms_ok=alarms_ok,
                  common=len(held), max_balance_kg=worst,
                  minimum_gram_det_over_trace2=min(rank), targets={})
    good = alarms_ok and gaps_ok and len(held) == 56 and worst <= 1e-5
    for k, pairs in errors.items():
        stats = a.summary(list(pairs.values()))
        mae = fmean(abs(pairs[i][0]) for i in held)
        hold = fmean(abs(held[i][k][0] - a.reading(samples[i],k)) for i in held)
        ok = (stats["maximum"] <= gate["max_error"][k[0]] and
              stats["coverage"] >= gate["min_coverage"] and mae < hold)
        good &= ok
        ramps = {}
        for g in ("up","down"):
            dates = [i for i in held if g in groups(samples[i]["time_s"])]
            a.require(len(dates) == 3, "missing ramp")
            before = fmean(abs(protected[i]["window"]["targets"][k][0] - a.reading(samples[i],k))
                           for i in dates)
            new = a.summary([pairs[i] for i in dates])
            ramps[g] = dict(new=new, previous_window_mae=before, better=new["mae"] < before)
        result["targets"][k] = dict(all_dates=stats, common_mae=mae, hold_mae=hold,
                                    peak_index=max(pairs,key=lambda i:abs(pairs[i][0])),
                                    ramps=ramps, passed=ok)
    improved = all(v["better"] for k, t in result["targets"].items() if k[0] == "q"
                   for v in t["ramps"].values())
    return dict(result, within_d02=good, flow_gain_on_both_ramps=improved)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("folder", type=Path)
    cli.add_argument("original", type=Path)
    cli.add_argument("checksum")
    cli.add_argument("--reference", type=Path, default=a.HERE.parents[1]/"transient"/"yamal")
    args = cli.parse_args()
    for line in (a.HERE/"propagation.sha256").read_text().splitlines():
        checksum, name = line.split()
        a.require(a.digest(a.HERE/name) == checksum, "changed method or protocol")
    a.require(a.commitment(args.folder) == json.loads((a.HERE/"verdict.json").read_bytes())["seal"],
              "protected experiment changed")
    path = args.folder/"propagation.jsonl"
    a.require(a.digest(path) == args.checksum, "new predictions changed")
    forecasts = [json.loads(s) for s in path.read_text().splitlines()]
    result = assess(forecasts, a.checked(args.folder), a.corpus(args.original,args.reference))
    print(json.dumps(result, indent=2, allow_nan=False, sort_keys=True))
    raise SystemExit(0 if result["within_d02"] and result["flow_gain_on_both_ramps"] else 1)
