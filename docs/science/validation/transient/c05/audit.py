"""Audit one C05 release test or a pair, retaining valid prefixes after interruption."""
import argparse
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import sys

INPUTS = {
    "GasLib-4197.net": "fc7b6837dd0ea2189df97f1c6b580299811ebae5f46f529a578ae016b6c694b1",
    "GasLib-4197.cs": "f52af22b29a790480f7ca8e291dd5de7f0f4bbed0094cf6e2e2c88d2b43ca338",
    "Nominations-4197-v1-20220119/nomination_hot_2476.scn":
        "a984c7d628ca9997ad0e526022a902b57eb6f931b1c82f1a1fc831302a621041",
}
POLICY = {"max_parcels_per_pipe": 256, "mole_fraction_bin_width": 0.01}
HOURS = set(range(3600, 86401, 3600))
# Pinned .net file, one nonempty transport column per pipe, 2 km hydraulic mesh.
PIPE_COUNT = 3537
CELL_COUNT = 4292
TEST_PREFIX = {
    False: b"test gaslib4197_global_gas_day_integrates_without_stopping ... ",
    True: b"test gaslib4197_global_gas_day_with_parcel_reduction ... ",
}


def preflight(root):
    for name, digest in INPUTS.items():
        if sha256((root / name).read_bytes()).hexdigest() != digest:
            raise ValueError(f"unexpected corpus for {name}")


def number(value):
    return type(value) in (float, int) and isfinite(value)


def integer(value, minimum=0):
    return type(value) is int and value >= minimum


def assess(rows, exit_code, reduced):
    last, elapsed, residual = 0, 0, 0.0
    hourly = set()
    errors = set()
    peaks = []
    for index, row in enumerate(rows, start=1):
        t = row["t_s"]
        if not (last < t <= last + 300.00000001 and elapsed <= row["elapsed_s"]
                and row["elapsed_s"] > 0 and integer(row.get("step"), 1)
                and row["step"] == index):
            errors.add("step sequence")
        if (row["node_count"] != 4197 or row["reduced"] is not reduced
                or type(row["detailed"]) is not bool):
            errors.add("scenario")
        if not (integer(row["parcels"]) and integer(row["max_per_pipe"], 1)
                and PIPE_COUNT - 1 + row["max_per_pipe"] <= row["parcels"]
                and row["parcels"] <= PIPE_COUNT * row["max_per_pipe"]
                and (not reduced or row["max_per_pipe"] <= POLICY["max_parcels_per_pipe"])):
            errors.add("parcel inventory")
        if not (integer(row["outside"]) and row["outside"] <= 4197
                and (row["worst_pa"] < 0 if row["outside"] else row["worst_pa"] == 0)):
            errors.add("pressure bounds")
        if not (0 < row.get("min_pa", 0) <= row.get("max_pa", 0)
                and row.get("linepack_kg", 0) > 0
                and len(row.get("outside_sha256", "")) == 64):
            errors.add("hydraulic observations")
        # Same order of additions as the fixed-step controller, with round-trip JSON.
        residual += row["step_kg"]
        if residual != row["cumulative_kg"]:
            errors.add("inconsistent cumulative mass balance")
        if integer(row["rss_peak_kib"], 1):
            peaks.append(row["rss_peak_kib"])
        else:
            errors.add("missing VmHWM")
        if row["detailed"] and t in HOURS:
            hourly.add(t)
        last, elapsed = t, row["elapsed_s"]
    if last != 86400 or hourly != HOURS:
        errors.add("incomplete day")
    if abs(residual) > 1e-7:
        errors.add("mass balance")
    if exit_code != 0:
        errors.add("process failed or interrupted")
    return {
        "numerical_pass": not errors, "errors": sorted(errors),
        "reduced": reduced, "exit_code": exit_code, "last_s": last, "elapsed_s": elapsed,
        "accepted": len(rows), "hours": len(hourly),
        "cumulative_kg": rows[-1]["cumulative_kg"] if rows else None,
        "max_step_kg": max((abs(r["step_kg"]) for r in rows), default=None),
        "peak_parcels": max((r["parcels"] for r in rows), default=None),
        "max_per_pipe": max((r["max_per_pipe"] for r in rows), default=None),
        "peak_rss_kib_at_steps": max(peaks, default=None),
        "min_pa": min((r["min_pa"] for r in rows if "min_pa" in r), default=None),
        "max_pa": max((r["max_pa"] for r in rows if "max_pa" in r), default=None),
        "outside_node_steps": sum(r["outside"] for r in rows),
        "max_outside": max((r["outside"] for r in rows), default=None),
        "worst_pa": min((r["worst_pa"] for r in rows), default=None),
    }


def audit(path, exit_code, reduced):
    """Keep the readable prefix if a termination cut a record in half."""
    rows, errors = [], []
    begin = end = None
    data = path.read_bytes()
    for line in data.splitlines():
        # With one test thread, libtest may print its status without a newline.
        if line.startswith(TEST_PREFIX[reduced] + b"C05-BEGIN "):
            line = line.removeprefix(TEST_PREFIX[reduced])
        if not line.startswith(b"C05"):
            continue
        tag, _, payload = line.partition(b" ")
        try:
            record = json.loads(payload)
            if not isinstance(record, dict):
                raise ValueError
            if tag == b"C05-BEGIN" and begin is None and not rows and end is None:
                begin = record
            elif tag == b"C05-END" and end is None and rows:
                end = record
            elif tag == b"C05" and end is None:
                fields = ("t_s", "elapsed_s", "step_kg", "cumulative_kg", "parcels",
                          "max_per_pipe", "node_count", "outside", "worst_pa")
                if not all(number(record.get(k)) for k in fields):
                    raise ValueError
                # Old interrupted traces lack the header and hydraulic diagnostics.
                # Preserve their progress but never certify them.
                if begin is not None or any(k in record for k in
                                            ("min_pa", "max_pa", "linepack_kg", "outside_sha256")):
                    if not all(number(record.get(k)) for k in ("min_pa", "max_pa", "linepack_kg")):
                        raise ValueError
                    digest = record["outside_sha256"]
                    if not isinstance(digest, str) or len(bytes.fromhex(digest)) != 32:
                        raise ValueError
                if not {"reduced", "detailed", "rss_peak_kib"} <= record.keys():
                    raise ValueError
                rows.append(record)
            else:
                raise ValueError
        except (ValueError, KeyError, OverflowError):
            errors.append("invalid or truncated record")
            break
    result = assess(rows, exit_code, reduced)
    if begin != {"inputs": INPUTS, "policy": POLICY if reduced else None}:
        errors.append("missing or incorrect input hashes or policy")
    else:
        result.update(begin)
    if (not end or any(end.get(k) != result[k] for k in
                       ("accepted", "hours", "cumulative_kg", "peak_parcels"))
            or not all(integer(end.get(k)) for k in ("rejected", "reductions"))
            or not integer(end.get("stages"), len(rows)) or end.get("cells") != CELL_COUNT
            or not all(number(end.get(k)) and end[k] > 0 for k in ("initializer_s", "integration_s"))):
        errors.append("missing or inconsistent final report")
    else:
        result["report"] = {k: end[k] for k in
                            ("stages", "cells", "rejected", "reductions", "initializer_s", "integration_s")}
    result["errors"].extend(errors)
    result["numerical_pass"] = not result["errors"]
    result["log_sha256"] = sha256(data).hexdigest()
    return result, rows


def compare(raw, reduced):
    """No interpolation or comparison of peaks over unequal recording periods."""
    def hourly(rows):
        return {r["t_s"]: r for r in rows if r["detailed"] and r["t_s"] in HOURS}

    left, right = hourly(raw), hourly(reduced)
    common = sorted(left.keys() & right.keys())
    if not common:
        return {"hours": 0}
    horizon = common[-1]
    result = {"hours": len(common), "last_s": horizon}
    for name, rows in (("raw", raw), ("reduced", reduced)):
        prefix = [r for r in rows if r["t_s"] <= horizon]
        result[name] = {
            "peak_rss_kib_at_steps": max((r["rss_peak_kib"] for r in prefix
                                           if integer(r["rss_peak_kib"], 1)), default=None),
            "peak_parcels": max(r["parcels"] for r in prefix),
            "max_per_pipe": max(r["max_per_pipe"] for r in prefix),
            "elapsed_s": prefix[-1]["elapsed_s"],
            "max_outside": max(r["outside"] for r in prefix),
            "worst_pa": min(r["worst_pa"] for r in prefix),
        }
    if all("outside_sha256" in row for t in common for row in (left[t], right[t])):
        result["different_violations_at_s"] = [
            t for t in common if left[t]["outside_sha256"] != right[t]["outside_sha256"]
        ]
        result["max_abs_hourly_delta"] = {
            k: max(abs(left[t][k] - right[t][k]) for t in common)
            for k in ("min_pa", "max_pa", "worst_pa", "outside", "linepack_kg", "cumulative_kg")
        }
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("--log", type=Path)
    parser.add_argument("--exit-code", type=int)
    parser.add_argument("--mode", choices=("raw", "reduced"))
    parser.add_argument("--compare-reduced", type=Path)
    parser.add_argument("--reduced-exit-code", type=int)
    args = parser.parse_args()
    preflight(args.corpus)
    pairing = args.compare_reduced is not None or args.reduced_exit_code is not None
    if pairing and (args.mode != "raw" or args.compare_reduced is None or args.reduced_exit_code is None):
        parser.error("comparison requires raw mode, reduced log and its exit code")
    if args.log is None and args.exit_code is None and args.mode is None:
        print("C05 corpus OK")
    elif args.log is None or args.exit_code is None or args.mode is None:
        parser.error("log, exit code and mode required together")
    else:
        verdict, samples = audit(args.log, args.exit_code, args.mode == "reduced")
        if pairing:
            other, reduced_samples = audit(args.compare_reduced, args.reduced_exit_code, True)
            verdict = {"raw": verdict, "reduced": other,
                       "common": compare(samples, reduced_samples),
                       "numerical_pass": verdict["numerical_pass"] and other["numerical_pass"]}
        print(json.dumps(verdict, indent=2, allow_nan=False))
        sys.exit(0 if verdict["numerical_pass"] else 1)
