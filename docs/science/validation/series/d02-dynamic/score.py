"""Seal predictions before opening the two masked series, then evaluate one fixed draw."""
import argparse
from collections import Counter
import math
from pathlib import Path
import statistics

from frozen import COUNT, PROTOCOL, STEP_MS, digest, number, read, require, sources, spec, write

METHODS = ("snapshot", "window")


def check_frames(frames, method, policy):
    require(len(frames) == COUNT, "Wrong prediction count")
    expected = {"method": method}
    if method == "window":
        expected["lookback_ms"] = policy["lookback_ms"]
    expected_flows = {edge["id"] for edge in spec()["network"]["edges"]}
    present, gaps, issues, ages = {}, [], Counter(), []
    maxima = {"max_nodal_residual_kg_s": 0.0, "max_pipe_residual_pa2": 0.0}
    historical = []
    for i, frame in enumerate(frames):
        require(frame["utc_ms"] == i * STEP_MS and frame["method"] == expected
                and frame["out_of_service"] == [], f"Grid, method or topology changed at {i}")
        flags = frame["issues"]
        issues.update(flags)
        state = frame["state"]
        if state is None:
            gaps.append(i)
            cause = ("flow_missing" if i in (155, 156) else
                     "pressure_stale" if method == "window" else "pressure_anchor_missing")
            require(cause in flags, f"Wrong refusal reason at {i}")
            continue
        age = frame["pressure_age_ms"]
        expected_age = (i - 75)*STEP_MS if method == "window" and i in (76, 77) else 0
        require(age == expected_age and age <= policy["max_pressure_age_ms"]
                and ("historical_pressure" in flags) == bool(age),
                f"Wrong timestamp or stale anchor at {i}")
        ages.append(age)
        if age:
            historical.append(i)
        for key in maxima:
            value = state[key]
            require(number(value) and 0 <= value <= policy[key], f"{key} at {i}")
            maxima[key] = max(maxima[key], value)
        pressures, flows = state["pressures_pa_abs"], state["flows_kg_s"]
        require(set(pressures) == set("ABCD") and set(flows) == expected_flows,
                f"Incomplete state at {i}")
        for value in [*pressures.values(), *flows.values(), state["slack_injection_kg_s"]]:
            require(number(value["value"]) and number(value["nominal_95_half_width"])
                    and value["nominal_95_half_width"] >= 0, "Invalid reconstructed value")
        require(all(p["value"] > 0 for p in pressures.values()), "Nonpositive pressure")
        wide = any(p["nominal_95_half_width"] > policy["max_pressure_half_width_pa"] for p in pressures.values())
        require(("wide_interval" in flags) == wide, "Unmarked uncertainty")
        present[i] = (pressures["D"], flows["dc"])
    require(gaps == policy[method + "_refusals"] and
            historical == (policy["historical_window_indices"] if method == "window" else []),
            f"Wrong observability mask for {method}")
    return present, {"issues": dict(issues), "refusals": gaps, "historical_indices": historical,
                     "max_published_age_ms": max(ages), **maxima}


def metrics(values, truth, channel, indices):
    indices = sorted(indices)
    errors = [values[i][channel]["value"] - truth[i][channel + 1] for i in indices]
    magnitudes = sorted(map(abs, errors))
    widths = [values[i][channel]["nominal_95_half_width"] for i in indices]
    covered = sum(abs(e) <= h for e, h in zip(errors, widths, strict=True))
    return {"count": len(errors), "mean_signed": statistics.fmean(errors),
            "mae": statistics.fmean(magnitudes), "max_abs": max(magnitudes),
            "rmse": math.sqrt(statistics.fmean(e*e for e in errors)),
            "p95_abs": magnitudes[math.ceil(.95*len(errors))-1],
            "mean_half_width": statistics.fmean(widths), "max_half_width": max(widths),
            "covered": covered, "coverage": covered/len(errors)}


def baseline(snapshot):
    last, held = None, {}
    for i in range(COUNT):
        if last is not None:
            held[i] = last
        if i in snapshot:
            last = snapshot[i]
    return held


def grade(values, truth, channel, common, held, protocol):
    result = metrics(values, truth, channel, values)
    cut = protocol["observations"]["bias_pc_start"]
    result["before_bias"] = metrics(values, truth, channel, [i for i in values if i < cut])
    result["after_bias"] = metrics(values, truth, channel, [i for i in values if i >= cut])
    result["common_count"] = len(common)
    result["common_mae"] = metrics(values, truth, channel, common)["mae"]
    result["previous_snapshot_mae"] = metrics(held, truth, channel, common)["mae"]
    rule = protocol["decision"]
    maximum = rule["pressure_max_abs_error_pa" if channel == 0 else "flow_max_abs_error_kg_s"]
    result["checks"] = {"coverage": result["coverage"] >= rule["coverage_lower_bound"],
                        "maximum": result["max_abs"] <= maximum,
                        "beats_hold": result["common_mae"] < result["previous_snapshot_mae"]}
    result["passed"] = all(result["checks"].values())
    return result


def commit(root, manifest_hash):
    manifest = root / "manifest.json"
    require(digest(manifest) == manifest_hash, "Manifest mismatch")
    content = read(manifest)
    require(content["sources"] == sources(), "Changed source")
    predictions = root / "predictions/estimate.json"
    require(digest(root / "measurements/observations.json") == content["data_sha256"], "Input changed")
    data = read(predictions)
    require(data["input_sha256"] == content["data_sha256"] and data["protocol_sha256"] == PROTOCOL
            and type(data["elapsed_ns"]) is int and data["elapsed_ns"] > 0, "Prediction metadata")
    seal = root / "commit.json"
    write(seal, {"manifest_sha256": manifest_hash, "predictions_sha256": digest(predictions)})
    print(f"commit_sha256={digest(seal)}")


def score(root, commit_hash):
    info = root / "commit.json"
    require(digest(info) == commit_hash, "Commit mismatch")
    frozen = read(info)
    manifest = root / "manifest.json"
    predictions = root / "predictions/estimate.json"
    require(digest(manifest) == frozen["manifest_sha256"]
            and digest(predictions) == frozen["predictions_sha256"], "Unsealed predictions or manifest")
    source = read(manifest)
    require(sources() == source["sources"] and
            digest(root / "measurements/observations.json") == source["data_sha256"], "Sources changed")
    data = read(predictions)
    protocol = spec()
    values, reports = {}, {}
    for method in METHODS:
        values[method], reports[method] = check_frames(data[method], method, protocol["estimator"])
    held = baseline(values["snapshot"])
    common = set(held).intersection(*values.values())
    require(len(common) == 282, "Missing comparison samples")
    hidden = root / "reserved/truth.json"
    seed = root / "reserved/seed.json"
    require(digest(hidden) == source["truth_sha256"] and digest(seed) == source["seed_sha256"],
            "Unsealed truth")
    reserved = read(hidden)
    truth = reserved["rows"]
    require(reserved["targets"] == protocol["targets"] and len(truth) == COUNT and all(
        len(row) == 3 and row[0] == i*STEP_MS and number(row[1]) and row[1] > 0 and number(row[2])
        for i, row in enumerate(truth)), "Wrong target grid or values")
    passed = True
    for method in METHODS:
        for channel, name in enumerate(("pressure_pa_abs", "flow_kg_s")):
            metric = grade(values[method], truth, channel, common, held, protocol)
            reports[method][name] = metric
            passed &= metric["passed"]
    return {"passed": passed, "reports": reports, "elapsed_ns": data["elapsed_ns"],
            "reference_checks": reserved["checks"], "manifest": source, "commit": frozen,
            "commit_sha256": commit_hash, "draw_for_reproduction": read(seed)["nonce"]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["commit", "score"])
    parser.add_argument("root", type=Path)
    parser.add_argument("sha256")
    args = parser.parse_args()
    if args.action == "commit":
        commit(args.root, args.sha256)
    else:
        result = score(args.root, args.sha256)
        write(args.root / "verdict.json", result)
        print(f"passed={result['passed']}")
        raise SystemExit(0 if result["passed"] else 1)
