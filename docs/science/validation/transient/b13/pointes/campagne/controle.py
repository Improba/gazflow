"""Recalculate the current-engine D14 campaign report from all raw exports."""
import argparse
from pathlib import Path
import statistics
import sys

from campagne import PLAN, checksum, read, require, sequence, settings_for

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from audit import BALANCE, GRID, M, P, Q, THRESHOLDS, counters, number, positive, timeline
from measure_d14 import campaign_workers, digest


def audit_run(root, case, build_hash):
    ramp, factor, label, arm, top, floor = case
    folder = root / "runs" / ramp / label
    meta = read(folder / "meta.json")
    record_path = folder / "record.json"
    stderr_path = folder / "stderr.log"
    dump = folder / "samples.json"
    require(campaign_workers(meta) == 2 and min(meta["container"]["quotas"]) == 2
            and meta["container"]["cores"] == meta["host"]["cores"], "CPU allocation mismatch")
    require(meta["binary"] == build_hash and meta["case"] == list(case)
            and meta["config"] == settings_for(factor, arm, top, floor),
            "Binary, label or configuration mismatch")
    require(meta["record_sha256"] == checksum(record_path)
            and meta["stderr_sha256"] == checksum(stderr_path)
            and meta["samples_sha256"] == (checksum(dump) if dump.exists() else None),
            "Raw output fingerprint mismatch")
    require(all(positive(meta[k]) for k in ("elapsed_s", "cpu_s", "peak_rss_kib")),
            "Invalid process usage")
    try:
        record = read(record_path)
    except ValueError:
        record = {}
    detail = record.get("detail", {})
    data = dict(code=meta["status"], outcome=record.get("outcome"),
                elapsed_s=meta["elapsed_s"], cpu_s=meta["cpu_s"], peak_rss_kib=meta["peak_rss_kib"],
                record_sha256=meta["record_sha256"], stderr_sha256=meta["stderr_sha256"],
                dump_sha256=meta["samples_sha256"], balance_ok=False, complete=False)
    if record.get("outcome") not in ("within_budget", "over_budget") or not dump.exists():
        data.update(reason=record.get("reason"),
                    failed_after_ms=record.get("elapsed_until_failure_ms"),
                    stderr=stderr_path.read_text(errors="replace"))
        return data, None, None
    samples = read(dump)
    stations = record["station_commands"]
    hashes = record["input_hashes"]
    require(record["study"] == "transient" and record["dataset"] == PLAN["dataset"]
            and record["scenario"] == "published_flows" and record["pressure_boundaries"] == {"source_1": 6e6}
            and record["mass_boundaries"] == 104 and record["budget_ms"] == 2000
            and record["rayon_threads"] == record["worker_budget"] == 2
            and (meta["status"], record["outcome"]) == ((0, "within_budget")
                                                       if record["duration_ms"] < 2000
                                                       else (1, "over_budget"))
            and len(stations) == PLAN["stations_forced_bypass"]
            and all(v["command"] == "forced_bypass" for v in stations.values())
            and detail["station_modes_at_end"] == dict.fromkeys(stations, "bypass")
            and detail["accepted_mode_changes"] == 0 and detail["cells"] == PLAN["cells"]
            and detail["simulated_seconds"] == 86400 and detail["physical_pipes"] == 141
            and set(hashes) == {f"GasLib-135.{ext}" for ext in ("net", "cs", "scn")}
            and all(map(digest, [*hashes.values(), record["network_hash"], record["conditions_hash"]])),
            "Unexpected D14 setup or outcome")
    timeline("d14", arm, samples, adaptive_max=top if arm == "default" else 300)
    balance = detail["linepack_balance_error_kg"]
    data.update(counters(arm, record, samples, balance))
    require(record["duration_ms"] <= meta["elapsed_s"] * 1000
            and digest(detail["sample_proof"]["samples_sha256"])
            and positive(detail["sample_proof"]["sample_bytes"])
            and digest(detail["terminal_state_hash"]), "Invalid duration or sample identity")
    points = set(samples[0][P]), set(samples[0][Q])
    require(tuple(map(len, points)) == (135, 170), "Unexpected D14 dimensions")
    for row in samples:
        require((set(row[P]), set(row[Q])) == points and positive(row[M])
                and all(map(positive, row[P].values())) and all(map(number, row[Q].values())),
                "Unexpected sampled pressures, signed flows or linepack")
    times = [s["time_s"] for s in samples]
    step_sizes = [b - a for a, b in zip([0, *times[:-1]], times, strict=True)]
    probes = [s for s in samples if s["time_s"] in GRID["d14"]]
    require([s["time_s"] for s in probes] == GRID["d14"], "Missing hourly sample")
    data.update(complete=True, signed_balance_kg=balance,
                balance_ok=abs(balance) <= BALANCE["d14"],
                full_sample_proof=detail["sample_proof"], terminal_state_hash=detail["terminal_state_hash"],
                min_step_s=min(step_sizes), max_step_s=max(step_sizes), hourly_samples=len(probes))
    identity = {k: v for k, v in record.items() if k not in ("duration_ms", "outcome", "detail")}
    return data, probes, identity


def gap(a, b, fraction=1):
    """Compare every point at exact common times and keep both values at each maximum."""
    limits = {field: value * fraction for field, value in THRESHOLDS["d14"].items()}
    report = dict(complete=False, within=False, thresholds=limits)
    if a is None or b is None:
        return report
    maxima = {}
    for left, right in zip(a, b, strict=True):
        require(left["time_s"] == right["time_s"], "Changed comparison grid")
        for field in limits:
            if field == M:
                first, second, point = left[field], right[field], None
                delta = abs(first - second)
            else:
                require(left[field].keys() == right[field].keys(), f"Changed keys in {field}")
                delta, point = max((abs(x - right[field][p]), p) for p, x in left[field].items())
                first, second = left[field][point], right[field][point]
            if field not in maxima or delta > maxima[field]["absolute"]:
                maxima[field] = dict(absolute=delta, point=point, time_s=left["time_s"],
                                     left_value=first, right_value=second)
    return dict(complete=True, within=all(maxima[k]["absolute"] <= v for k, v in limits.items()),
                maxima=maxima, thresholds=limits)


def timing(runs, field, scale):
    seconds = [runs[name][field] * scale for name in ("run1", "run2", "run3") if runs[name]["complete"]]
    return dict(n=len(seconds), observations_s=seconds,
                median_s=statistics.median(seconds) if seconds else None,
                min_s=min(seconds) if seconds else None, max_s=max(seconds) if seconds else None,
                under_2_s=sum(x < PLAN["timing"]["historical_s"] for x in seconds),
                at_most_10_s=sum(x <= PLAN["timing"]["calm_practical_upper_s"] for x in seconds))


def audit(root):
    build = read(root / "build.json")
    require(build["revision"] == PLAN["revision"] and build["back_tree"] == PLAN["back_tree"]
            and build["binary_sha256"] == checksum(root / "bench")
            and build["overlay_sha256"] == checksum(root / "d14-proof.rs")
            and build["bench_fresh"] is False
            and build["engine_fresh"] == {"gazflow_core": False, "gazflow_io": False},
            "Unexpected build provenance")
    require(PLAN == read(root / "plan.json"), "Changed experiment plan")
    expected = dict(THRESHOLDS["d14"], final_balance_abs_kg=BALANCE["d14"],
                    reference_threshold_fraction=.25, fixed_rejections_allowed=0)
    require(expected == PLAN["acceptance"]
            and GRID["d14"] == list(range(3600, 86401, 3600)), "B13 criteria changed")
    source = read(root / "sources.json")
    require(source["revision"] == PLAN["revision"] and source["back_tree"] == PLAN["back_tree"]
            and source["tracked_backend_files"] > 0, "Unexpected source provenance")
    cases = {ramp: {} for ramp in PLAN["ramp_order"]}
    probes = {ramp: {} for ramp in PLAN["ramp_order"]}
    shared_identity = None
    for case in sequence():
        ramp, _, name, *_ = case
        try:
            row, samples, identity = audit_run(root, case, build["binary_sha256"])
            if identity is not None:
                if shared_identity is None:
                    shared_identity = identity
                require(identity == shared_identity, "Inputs changed between cases")
        except (ValueError, KeyError, TypeError, OSError) as exc:
            row, samples = dict(complete=False, balance_ok=False, audit_error=str(exc)), None
        cases[ramp][name], probes[ramp][name] = row, samples

    report = {}
    for ramp, rows in cases.items():
        coarse, fine = probes[ramp]["ref150"], probes[ramp]["ref75"]
        reference = gap(coarse, fine, .25)
        reference["adequate"] = reference["within"] and all(
            rows[name]["balance_ok"] for name in ("ref150", "ref75")
        )
        adaptive = {}
        for label in ("a1800", "a300") if ramp == "r001" else ("a1800",):
            runs = {name: rows[f"{label}-{name}"] for name in ("warmup", "run1", "run2", "run3")}
            for name, row in runs.items():
                row["versus_75_s"] = gap(probes[ramp][f"{label}-{name}"], fine)
                row["passed_b13"] = reference["adequate"] and row["balance_ok"] and row["versus_75_s"]["within"]
            hashes = [(row.get("dump_sha256"), row.get("full_sample_proof"), row.get("terminal_state_hash"))
                      for row in runs.values()]
            adaptive[label] = dict(
                passed_b13=all(row["passed_b13"] for row in runs.values()), runs=runs,
                same_trajectory=all(row["complete"] for row in runs.values()) and all(x == hashes[0] for x in hashes),
                simulation=timing(runs, "duration_ms", .001), process=timing(runs, "elapsed_s", 1),
            )
        report[ramp] = dict(ramp_factor=PLAN["ramp_order"][ramp], reference=reference,
                            fixed={name: rows[name] for name in ("ref150", "ref75")}, adaptive=adaptive)
    return dict(build=build, sources=source, host=read(root / "host.json"), inputs=shared_identity,
                docker_image=(root / "image.txt").read_text().strip(),
                passed_b13=all(group["passed_b13"] for row in report.values()
                               for group in row["adaptive"].values()), ramps=report)


if __name__ == "__main__":
    import json

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    result = audit(args.raw.resolve())
    print(json.dumps(result, indent=2, allow_nan=False))
    raise SystemExit(0 if result["passed_b13"] else 1)
