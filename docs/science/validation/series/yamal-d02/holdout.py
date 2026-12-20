"""One independent trajectory. Separate private preparation, blind commitment and scoring."""
import argparse
from hashlib import sha256
import json
from math import isfinite, sqrt
from pathlib import Path
from statistics import fmean

import audit as a
import estimate as e

HERE = Path(__file__).resolve().parent
SEED = "yamal-d02/holdout-01"
P, Q = "pressure_pa_abs", "mass_flow_kg_s"
OBS, PRED, MANIFEST = "observations.jsonl", "propagation.jsonl", "manifest.json"
require = a.require


def checked_sources():
    sealed = {}
    for line in (HERE/"holdout.sha256").read_text().splitlines():
        checksum, name = line.split()
        require(a.digest(HERE/name) == checksum, "changed source: " + name)
        sealed[name] = checksum
    require(set(sealed) == {"audit.py","estimate.py","propagate.py","protocol.json","holdout.py"},
            "incomplete source seal")
    return sealed


def unique(pairs):
    require(len(pairs) == len(dict(pairs)), "duplicate JSON key")
    return dict(pairs)


def positive(x):
    return type(x) in (float,int) and isfinite(x) and x > 0


def parse(raw):
    row = json.loads(raw, object_pairs_hook=unique)
    require(isinstance(row, dict) and "error" not in row, "invalid reference run")
    samples = row["samples"]
    require(isinstance(samples,list) and len(samples) in (59,60), "expected 59 or 60 snapshots")
    origin = samples[0]["time_s"]
    require(type(origin) in (float,int) and isfinite(origin) and origin >= 0, "invalid origin")
    for i, sample in enumerate(samples):
        require(sample["time_s"] == origin+i*e.DT, "irregular physical time")
        for field in (P,Q):
            v = sample[field]
            require(isinstance(v,list) and len(v) == 122 and all(map(positive,v)),
                    "expected 122 strictly positive finite values in " + field)
    return samples


def observations(samples):
    for i, sample in enumerate(samples):
        values = {}
        for key in e.CHANNELS:
            if i in a.PROTOCOL["missing_"+key[0]]:
                continue
            block = sha256(f"{SEED}/{i}/{key}".encode()).digest()
            u = int.from_bytes(block[:8], "big")/2**64
            noise = sqrt(12)*a.PROTOCOL["stddev"][key[0]]*(u-.5)
            shift = a.FAULT["offset"] if key == a.FAULT["sensor"] and i in a.BIAS else 0
            values[key] = a.reading(sample,key)+noise+shift
        yield {"time_s":(i+1)*e.DT, "readings":values}


def prepare(raw):
    samples = parse(raw)
    visible = a.encode(observations(samples))
    manifest = dict(sources=checked_sources(), seed=SEED, n=len(samples),
                    origin_s=samples[0]["time_s"], interval_s=e.DT,
                    reference_sha256=sha256(raw).hexdigest(),
                    observations_sha256=sha256(visible).hexdigest())
    return a.encode([manifest]), visible


def committed(folder):
    manifest = json.loads((folder/MANIFEST).read_bytes(), object_pairs_hook=unique)
    require(manifest["sources"] == checked_sources() and manifest["seed"] == SEED,
            "changed method or seed")
    require(manifest["observations_sha256"] == a.digest(folder/OBS), "observations changed")
    raw = (folder/PRED).read_bytes()
    predictions = [json.loads(line, object_pairs_hook=unique) for line in raw.splitlines()]
    require(len(predictions) == manifest["n"], "wrong number of forecasts")
    for i,row in enumerate(predictions):
        require(row["time_s"] == (i+1)*e.DT and row["uncertain"] is True, "time or label")
        require(isfinite(row["diagnostics"]["balance_kg"]), "invalid balance")
        if row["targets"] is not None:
            require(set(row["targets"]) == set(e.TARGETS), "wrong targets")
            for x,r in row["targets"].values():
                require(positive(x) and positive(r), "invalid estimate or uncertainty")
    pair = dict(manifest_sha256=a.digest(folder/MANIFEST), predictions_sha256=sha256(raw).hexdigest())
    return sha256(a.encode([pair])).hexdigest(), pair, predictions


def score(raw, rows):
    samples = parse(raw)
    gate = a.PROTOCOL["decision"]
    refusals, held, last, errors = [], {}, None, {k:{} for k in e.TARGETS}
    alarms, freshness, balance = {}, True, 0.
    age = 0
    for i,(sample,obs,row) in enumerate(zip(samples,observations(samples),rows,strict=True)):
        visible = obs["readings"]
        age = 0 if "p0" in visible else age+e.DT
        freshness &= row["pressure_age_s"] == age
        balance = max(balance,abs(row["diagnostics"]["balance_kg"]))
        if row["alarm"] is not None:
            alarms[str(i)] = row["alarm"]
        if row["targets"] is None:
            refusals.append(i)
        else:
            for k,(v,r) in row["targets"].items():
                errors[k][i] = (v-a.reading(sample,k),r)
            if last is not None and len(visible)==len(e.CHANNELS):
                held[i] = last
        if len(visible) == len(e.CHANNELS):
            last = e.predict(e.screen(visible)[3],0)["targets"]
    alarms_ok = alarms == {str(i):a.FAULT["sensor"] for i in a.BIAS}
    gaps_ok = freshness and refusals == a.PROTOCOL["refusals"]["window"]
    good = alarms_ok and gaps_ok and balance <= 1e-5 and len(held) == len(samples)-4
    results = {}
    for k,pairs in errors.items():
        stats = a.summary(list(pairs.values()))
        peak = max(pairs,key=lambda i:abs(pairs[i][0]))
        current = fmean(abs(pairs[i][0]) for i in held)
        hold = fmean(abs(held[i][k][0]-a.reading(samples[i],k)) for i in held)
        within = (stats["maximum"] <= gate["max_error"][k[0]]
                  and stats["coverage"] >= gate["min_coverage"] and current < hold)
        good &= within
        results[k] = dict(all_dates=stats, peak_index=peak, peak_time_s=samples[peak]["time_s"],
                          common_mae=current, hold_mae=hold, passed=within)
    return dict(passed=good, targets=results, common=len(held), n=len(samples),
                alarms=alarms, alarms_ok=alarms_ok, gaps_ok=gaps_ok, refusals=refusals,
                max_balance_kg=balance)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    steps = cli.add_subparsers(dest="phase", required=True)
    for name in ("prepare","commit","score"):
        sub = steps.add_parser(name)
        sub.add_argument("folder", type=Path)
        if name != "commit":
            sub.add_argument("--trajectory", type=Path, required=True)
        if name == "commit":
            sub.add_argument("--manifest", required=True)
        if name == "score":
            sub.add_argument("--commit", required=True)
    args = cli.parse_args()
    folder = args.folder
    if args.phase == "prepare":
        require(not any(folder.iterdir()), "fresh result directory required")
        metadata, stream = prepare(args.trajectory.read_bytes())
        for name, content in ((OBS,stream),(MANIFEST,metadata)):
            with (folder/name).open("xb") as file:
                file.write(content)
        print(a.digest(folder/MANIFEST))
    elif args.phase == "commit":
        require(a.digest(folder/MANIFEST) == args.manifest, "manifest changed")
        print(committed(folder)[0])
    else:
        seal, pair, predictions = committed(folder)
        require(seal == args.commit, "prediction seal changed")
        raw = args.trajectory.read_bytes()
        meta, stream = prepare(raw)
        require(meta == (folder/MANIFEST).read_bytes() and stream == (folder/OBS).read_bytes(),
                "changed trajectory or observations")
        verdict = score(raw, predictions)
        verdict.update(pair, commit_sha256=seal, reference_sha256=sha256(raw).hexdigest())
        print(json.dumps(verdict, sort_keys=True, indent=2, allow_nan=False))
        raise SystemExit(0 if verdict["passed"] else 1)
