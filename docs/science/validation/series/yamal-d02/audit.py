"""Separate evaluator. Prepare only visible data, pin predictions, then score once."""
import argparse
from hashlib import sha256
import importlib.util
import json
from math import ceil, isfinite, sqrt
from pathlib import Path
from statistics import fmean

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
TARGETS = PROTOCOL["targets"]
FAULT = PROTOCOL["fault"]
BIAS = range(FAULT["first"], FAULT["last"] + 1)
METHODS = ("snapshot", "window")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def sources():
    expected = {}
    for line in (HERE / "frozen.sha256").read_text().splitlines():
        checksum, name = line.split()
        require(digest(HERE/name) == checksum, "changed method, protocol or evaluator")
        expected[name] = checksum
    require(set(expected) == {"protocol.json", "estimate.py", "audit.py"}, "incomplete seal")
    return expected


def corpus(folder, reference):
    require(digest(reference/"sources.sha256") == PROTOCOL["manifest_sha256"],
            "unexpected corpus")
    spec = importlib.util.spec_from_file_location("yamal", reference/"compare.py")
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    require(m.REVISION == PROTOCOL["commit"], "unexpected revision")
    raw, _ = m.verified(folder, False)
    first = raw["yamal-europe-snapshot-0.json"]
    require(abs(first["time"] - 1440) < .001, "unexpected origin")
    for key in ("initial_pipe_pressure", "initial_pipe_flow"):
        profile = first[key]["1"]
        require(len(profile["distance"]) == len(profile["value"]) == 122 and
                all(abs(x-j*122000/121) < 1e-6 for j, x in enumerate(profile["distance"])),
                "unexpected coordinates")
    head = {"time_s":1440, m.P:first["initial_pipe_pressure"]["1"]["value"],
            m.Q:first["initial_pipe_flow"]["1"]["value"]}
    return [head] + m.reference(raw)


def reading(sample, key):
    field = "pressure_pa_abs" if key[0] == "p" else "mass_flow_kg_s"
    return sample[field][int(key[1:])]


def observations(samples):
    require(not set(PROTOCOL["sensors"]).intersection(TARGETS), "target leakage")
    for index, sample in enumerate(samples):
        values = {}
        for key in PROTOCOL["sensors"]:
            if index in PROTOCOL["missing_"+key[0]]:
                continue
            block = sha256(f"{PROTOCOL['schema']}/{index}/{key}".encode()).digest()
            u = int.from_bytes(block[:8], "big") / 2**64
            noise = sqrt(12) * PROTOCOL["stddev"][key[0]] * (u - .5)
            shift = FAULT["offset"] if key == FAULT["sensor"] and index in BIAS else 0
            values[key] = reading(sample, key) + noise + shift
        yield {"time_s":sample["time_s"], "readings":values}


def encode(rows):
    return "".join(json.dumps(row, sort_keys=True, allow_nan=False)+"\n" for row in rows).encode()


def commitment(folder):
    # The commitment phase has no argument for a reference corpus.
    result = sources()
    for name in ("observations.jsonl", "predictions.jsonl"):
        result[name] = digest(folder/name)
    return sha256(json.dumps(result, sort_keys=True).encode()).hexdigest()


def checked(folder):
    rows = [json.loads(line) for line in (folder/"predictions.jsonl").read_text().splitlines()]
    require(len(rows) == PROTOCOL["samples"], "missing date")
    for i, row in enumerate(rows):
        require(row["time_s"] == (i+1)*1440, "time mismatch")
        for method in METHODS:
            report = row[method]
            if report is None:
                continue
            require(report["uncertain"] is True and set(report["targets"]) == set(TARGETS),
                    "missing label or target")
            for x, r in report["targets"].values():
                require(all(type(v) in (float,int) and isfinite(v) and v > 0 for v in (x,r)),
                        "invalid prediction")
    return rows


def summary(pairs):
    errors = [abs(e) for e,_ in pairs]
    return dict(n=len(errors), mae=fmean(errors), signed_mean=fmean(e for e,_ in pairs),
                rmse=sqrt(fmean(e*e for e,_ in pairs)), maximum=max(errors),
                p95=sorted(errors)[ceil(.95*len(errors))-1],
                coverage=fmean(abs(e)<=r for e,r in pairs), mean_radius=fmean(r for _,r in pairs))


def evaluate(rows, samples):
    alerts = {str(i):row["alarm"] for i,row in enumerate(rows) if row["alarm"] is not None}
    alarms_ok = alerts == {str(i):FAULT["sensor"] for i in BIAS}
    missing = {m:[i for i,r in enumerate(rows) if r[m] is None] for m in METHODS}
    gaps_ok = missing == PROTOCOL["refusals"] and all(
        r[m]["pressure_age_s"] == (1440 if i in PROTOCOL["missing_p"] else 0)
        for i,r in enumerate(rows) for m in METHODS if r[m] is not None)
    held, previous = {}, None
    for i, row in enumerate(rows):
        if previous is not None and all(row[m] for m in METHODS):
            held[i] = previous
        if row["snapshot"]:
            previous = row["snapshot"]["targets"]
    result = dict(alarms=alerts, alarms_ok=alarms_ok, missing=missing, gaps_ok=gaps_ok,
                  common=len(held), methods={})
    gate = PROTOCOL["decision"]
    passed = alarms_ok and gaps_ok and len(held) == 56
    for method in METHODS:
        targets = {}
        for key in TARGETS:
            truth = [reading(s,key) for s in samples]
            pairs = {}
            for i,row in enumerate(rows):
                if row[method]:
                    value, radius = row[method]["targets"][key]
                    pairs[i] = (value - truth[i], radius)
            overall = summary(list(pairs.values()))
            current = fmean(abs(pairs[i][0]) for i in held)
            persistence = fmean(abs(last[key][0] - truth[i]) for i,last in held.items())
            ok = (current < persistence and overall["maximum"] <= gate["max_error"][key[0]]
                  and overall["coverage"] >= gate["min_coverage"])
            passed &= ok
            targets[key] = dict(all_dates=overall, peak_index=max(pairs,key=lambda i:abs(pairs[i][0])),
                                common_mae=current, hold_mae=persistence, passed=ok,
                                biased=summary([v for i,v in pairs.items() if i in BIAS]),
                                clean=summary([v for i,v in pairs.items() if i not in BIAS]))
        result["methods"][method] = targets
    return dict(result, passed=passed)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("phase", choices=("prepare","commit","score"))
    cli.add_argument("folder", type=Path)
    cli.add_argument("--original", type=Path)
    cli.add_argument("--reference", type=Path, default=HERE.parents[1]/"transient"/"yamal")
    cli.add_argument("--seal")
    args = cli.parse_args()
    sources()
    if args.phase == "commit":
        checked(args.folder)
        print(commitment(args.folder))
    elif args.phase == "prepare":
        data = corpus(args.original, args.reference)
        with (args.folder/"observations.jsonl").open("xb") as stream:
            stream.write(encode(observations(data)))
    else:
        require(commitment(args.folder)==args.seal, "commit mismatch")
        predictions = checked(args.folder)
        data = corpus(args.original, args.reference)
        require(encode(observations(data))==(args.folder/"observations.jsonl").read_bytes(),
                "invalid observation history")
        verdict = evaluate(predictions, data)
        verdict.update(seal=args.seal, inputs=sources())
        print(json.dumps(verdict, allow_nan=False, sort_keys=True, indent=2))
        raise SystemExit(0 if verdict["passed"] else 1)
