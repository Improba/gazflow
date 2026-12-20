"""Check the common grids without interpolation. Exit 1 for a numerical failure."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path

from run_d14 import ARMS, require, settings, time_limits
from measure_d14 import campaign_workers, digest, positive

P, Q, M = "pressure_pa_abs", "mass_flow_kg_s", "linepack_kg"
THRESHOLDS = {"tube": {P: 50, Q: .05, M: .1}, "d14": {P: 100, Q: .01, M: 10}}
BALANCE = {"tube": 1e-6, "d14": 1e-3}
GRID = {"tube": list(range(10, 121, 10)), "d14": list(range(3600, 86401, 3600))}
TUBE_STEPS = {"default": 5, "embedded": 5, "coarse": .125, "fine": .0625}


def number(x):
    return type(x) in (float, int) and math.isfinite(x)


def demand(time):
    return 2 + time / 15 if time <= 30 else max(-2, 4 - (time - 30) / 10)


def timeline(case, name, steps, complete=True, refinement=1, adaptive_max=300):
    times = [s["time_s"] for s in steps]
    maximum = (TUBE_STEPS if case == "tube" else time_limits(adaptive_max))[name]
    imposed = name in ("coarse", "fine")
    if imposed and case == "tube":
        maximum /= refinement
    last = 0
    for t in times:
        require(positive(t) and last < t <= GRID[case][-1] and t - last <= maximum + 1e-9,
                "Invalid time, step length or order")
        if imposed:
            require(t - last == maximum, "Reference was not run at the imposed step")
        last = t
    common = set(GRID[case])
    require([t for t in times if t in common] ==
            [t for t in GRID[case] if complete or t <= last], "Missing common instant")


def counters(name, record, steps, balance):
    detail = record["detail"]
    accepted = detail["accepted_steps"]
    rejected = detail["rejected_steps"]
    stages = detail["implicit_stages"]
    require(all(type(x) is int and x >= 0 for x in (accepted, rejected, stages))
            and accepted == len(steps) and stages % 2 == 0 and positive(record["duration_ms"]) and number(balance),
            "Inconsistent counters, duration or conservation")
    if name in ("coarse", "fine"):
        require(stages == 2 * accepted and rejected == 0, "Reference rejections")
    else:
        # Without a restart the first embedded step still needs the two half steps.
        minimum = 6 * accepted if name == "default" else 2 * accepted + 4
        require(stages >= minimum + 2 * rejected and (rejected or stages == minimum),
                "Inconsistent adaptive stage count")
    return dict(duration_ms=record["duration_ms"], accepted_steps=accepted, rejected_steps=rejected,
                implicit_stages=stages, absolute_balance_kg=abs(balance))


def tube(data, refined=False):
    factor = 4 if refined else 1
    cells = 50 * factor
    require(data.get("cells", 50) == cells, "Changed spatial resolution")
    require([r["name"] for r in data["runs"]] == list(ARMS), "Unexpected arm or order")
    require(data["network"]["edges"] == [{"kind": "pipe", "id": "line", "from": "a", "to": "b",
                                            "length_m": 500, "diameter_m": .8, "roughness_m": 0}]
            and data["network"]["nodes"] == [dict(id="a", kind="entry", elevation_m=0),
                                             dict(id="b", kind="exit", elevation_m=0)],
            "Changed tube geometry")
    knots = data["schedule"]["knots"]
    require([k["time_s"] for k in knots] == [0] + GRID["tube"], "Changed schedule")
    for k in knots:
        time = k["time_s"]
        require(k["conditions"]["mass_injection_kg_s"] == {"b": -demand(time)}
                and k["conditions"]["pressure_pa_abs"] == {"a": 3e6}
                and k["transition"] == ("linear" if time else "hold"), "Changed tube forcing")
    stats, probes = {}, {}
    for run in data["runs"]:
        name, steps = run["name"], run["steps"]
        adaptive = name in ("default", "embedded")
        maximum = TUBE_STEPS[name] if adaptive else TUBE_STEPS[name] / factor
        control = dict(adaptive=adaptive, max_seconds=maximum, min_seconds=.05 / factor,
                       relative_tolerance=.0001, max_step_ratio=2,
                       absolute_density_kg_m3=1e-6, absolute_flow_kg_s=1e-6, absolute_temperature_k=.001)
        if name == "embedded":
            control["error_estimator"] = "embedded"
        require(run["control"] == control, "Changed controller")
        timeline("tube", name, steps, "error" not in run, factor)
        errors = [s["normalized_error"] for s in steps]
        balances = [s["cumulative_balance_kg"] for s in steps]
        require(all(s["integrator"] == "tr_bdf2" for s in steps) and all(map(number, balances))
                and all((number(x) and 0 <= x <= 1) if adaptive else x is None for x in errors),
                "Unexpected stage, accepted estimator or balance")
        if "error" in run:
            require("detail" not in run and run["error"], "Invalid failure")
            stats[name] = dict(error=run["error"], prefix_steps=len(steps),
                               last_s=steps[-1]["time_s"] if steps else 0)
            continue
        detail = run["detail"]
        require(detail["restart_euler_steps"] == 0 and detail["step_reductions"] == [],
                "Unplanned restart or reduction")
        stats[name] = counters(name, run, steps, max(map(abs, balances)))
        stats[name]["max_normalized_error"] = max(errors) if adaptive else None
        probes[name] = detail["samples"]
        require([s["time_s"] for s in probes[name]] == GRID["tube"], "Changed probe grid")
    report = compare("tube", probes, stats, cells)
    if refined:
        report.update(case="tube-refined", cells=cells)
    return report


def d14(folder, maximum=300):
    stats, probes, frozen = {}, {}, None
    for name in ARMS:
        meta = json.loads((folder / (name + ".meta.json")).read_bytes())
        require(meta.get("adaptive_max_s", 300) == maximum, "Changed adaptive ceiling")
        budget = campaign_workers(meta)
        raw = (folder / (name + ".json")).read_bytes()
        dump = (folder / (name + ".samples.json")).read_bytes()
        require(meta["config"] == settings(name, budget, maximum) and digest(meta["binary"])
                and meta["record_sha256"] == sha256(raw).hexdigest()
                and meta["samples_sha256"] == sha256(dump).hexdigest(), "Changed build, dump or command")
        record, steps = json.loads(raw), json.loads(dump)
        detail = record["detail"]
        stations = record["station_commands"]
        hashes = record["input_hashes"]
        require(record["study"] == "transient" and record["dataset"] == "GasLib-135"
                and record["scenario"] == "published_flows" and record["pressure_boundaries"] == {"source_1": 6e6}
                and record["mass_boundaries"] == 104 and record["budget_ms"] == 2000
                and record["rayon_threads"] == 1 and record["worker_budget"] == budget
                and (meta["status"], record["outcome"]) == ((0, "within_budget")
                    if record["duration_ms"] < 2000 else (1, "over_budget"))
                and len(stations) == 29 and all(v["command"] == "forced_bypass" for v in stations.values())
                and detail["station_modes_at_end"] == dict.fromkeys(stations, "bypass")
                and detail["accepted_mode_changes"] == 0 and detail["cells"] == 3533
                and detail["simulated_seconds"] == 86400 and detail["physical_pipes"] == 141
                and set(hashes) == {f"GasLib-135.{ext}" for ext in ("net", "cs", "scn")}
                and all(map(digest, [*hashes.values(), record["network_hash"], record["conditions_hash"]])),
                "Unexpected D14 setup or outcome")
        identity = (meta["host"], meta["container"], meta["binary"], meta.get("shared_environment"),
                    {k: v for k, v in record.items() if k not in ("duration_ms", "outcome", "detail")})
        if frozen is None:
            frozen = identity
        require(frozen == identity, "Changed inputs or resources")
        timeline("d14", name, steps, adaptive_max=maximum)
        stats[name] = counters(name, record, steps, detail["linepack_balance_error_kg"])
        for field in ("cpu_s", "peak_rss_kib", "elapsed_s"):
            require(positive(meta[field]), "Invalid resource measurement")
            stats[name][field] = meta[field]
        require(record["duration_ms"] <= meta["elapsed_s"] * 1000, "Impossible duration")
        probes[name] = [s for s in steps if s["time_s"] in GRID["d14"]]
    result = compare("d14", probes, stats)
    result.update(input_hashes=hashes, binary=meta["binary"], adaptive_max_s=maximum,
                  allocation=meta["host"].get("mode", "pinned"))
    return result


def compare(case, probes, stats, cells=50):
    """Report each maximum with its location. Missing arms never gain a pass."""
    signatures = None
    for name, samples in probes.items():
        require([s["time_s"] for s in samples] == GRID[case], "Incomplete or reordered samples")
        for sample in samples:
            p, q = sample[P], sample[Q]
            keys = (set(p), set(q))
            if signatures is None:
                signatures = keys
            require(signatures == keys and positive(sample[M]) and all(map(positive, p.values()))
                    and all(map(number, q.values())), "Missing point or invalid physical value")
            if case == "tube":
                require(keys == (set(map(str, range(cells + 1))),) * 2 and abs(p["0"] - 3e6) < .01
                        and abs(q[str(cells)] - demand(sample["time_s"])) < 1e-6, "Incorrect tube boundary")
            else:
                require((len(p), len(q)) == (135, 170), "Unexpected D14 dimensions")
        if case == "tube":
            require(samples[0][Q]["0"] > 0 > samples[-1][Q]["0"], "No inlet reversal")

    def gap(left, right, factor=1):
        if left not in probes or right not in probes:
            return {"within": False, "incomplete": True}
        maxima = {}
        for a, b in zip(probes[left], probes[right], strict=True):
            for field in THRESHOLDS[case]:
                if field == M:
                    delta, key = abs(a[field] - b[field]), None
                else:
                    delta, key = max((abs(x - b[field][k]), k) for k, x in a[field].items())
                if field not in maxima or delta > maxima[field]["absolute"]:
                    maxima[field] = dict(absolute=delta, point=key, time_s=a["time_s"])
        return dict(maxima=maxima, within=all(maxima[k]["absolute"] <= v * factor
                                               for k, v in THRESHOLDS[case].items()))

    reference = gap("coarse", "fine", .25)
    for name, row in stats.items():
        row["balance_ok"] = name in probes and row["absolute_balance_kg"] <= BALANCE[case]
    adequate = reference["within"] and all(stats[n]["balance_ok"] for n in ("coarse", "fine"))
    results = {}
    for name in ("default", "embedded"):
        deviation = gap(name, "fine")
        results[name] = dict(deviation, passed=adequate and deviation["within"] and stats[name]["balance_ok"])
    return dict(case=case, metrics=stats, reference=reference, reference_adequate=adequate,
                versus_fine=results, direct=gap("embedded", "default"),
                passed=all(row["passed"] for row in results.values()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=("tube", "tube-refined", "d14"))
    parser.add_argument("source", type=Path)
    parser.add_argument("--adaptive-max", type=int, default=300, choices=(300, 900, 1800, 3600))
    args = parser.parse_args()
    if args.case == "d14":
        result = d14(args.source, args.adaptive_max)
    else:
        require(args.adaptive_max == 300, "Adaptive ceiling only available on D14")
        result = tube(json.loads(args.source.read_bytes()), refined=args.case == "tube-refined")
    print(json.dumps(result, indent=2, allow_nan=False))
    raise SystemExit(0 if result["passed"] else 1)
