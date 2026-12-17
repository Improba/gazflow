"""Audit the bounded C05 experiment against the failed 256 control and optionally the raw run."""
import argparse
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import runpy
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
BASE = SimpleNamespace(**runpy.run_path(str(HERE.parent / "audit.py")))
SHA = "41f962378c741a5b6a2fc7f5e310e5c7f9e001b8d1aa12241a818824d9c4a2b7"
CONTROL_OBSERVATIONS = "57f7d407744e1c1671499c3bff9fb7c4e080e9428d3f326e6103cc3fdac6f38d"
LIBTEST = b"test gaslib4197_shared_reserve ... "
EXCLUDED = {"elapsed_s", "rss_peak_kib"}
KEYS = ["initial", "final", "injected", "withdrawn", "fuel"]


def require(ok, label):
    if not ok:
        raise ValueError(label)


protocol_bytes = (HERE / "protocol.json").read_bytes()
require(hashlib.sha256(protocol_bytes).hexdigest() == SHA, "protocol SHA")
SPEC = json.loads(protocol_bytes)
LOCAL = SPEC["base_parcels_per_pipe"]
CAP = SPEC["policy"]["max_parcels_per_pipe"]
TRACKED = SPEC["tracked_pipe"]


def check_columns(row):
    counts = row["columns"]
    require(counts and all(k == str(int(k)) and 1 <= int(k) <= CAP
                           and BASE.integer(v, 1) for k, v in counts.items()), "column counts")
    require(sum(counts.values()) == SPEC["network_pipes"], "pipe coverage")
    require(BASE.integer(row["parcels"], 1) and BASE.integer(row["max_per_pipe"], 1)
            and sum(int(k)*v for k, v in counts.items()) == row["parcels"]
            and max(map(int, counts)) == row["max_per_pipe"], "parcel inventory")
    require(row["parcels"] <= SPEC["max_active_parcels_per_accepted_state"], "network capacity")
    require(all(k.startswith("pipe_") and BASE.integer(n, LOCAL+1) for k, n in row["extra"].items())
            and Counter(row["extra"].values()) == {int(k): v for k, v in counts.items() if int(k) > LOCAL},
            "excess columns")
    tracked = row["tracked"]
    require(BASE.integer(tracked, 1) and str(tracked) in counts and BASE.number(row["tracked_kg"])
            and row["tracked_kg"] > 0
            and row["extra"].get(TRACKED) == (tracked if tracked > LOCAL else None), "tracked pipe")
    used = sum(n - LOCAL for n in row["extra"].values())
    require(used <= SPEC["reserve_per_accepted_state"], "shared capacity")
    return used


def comparable(row):
    return {k: v for k, v in row.items() if k not in EXCLUDED}


def prefix(control, candidate):
    require(len(candidate) >= len(control), "shorter than control")
    for a, b in zip(control, candidate):
        for key, value in comparable(a).items():
            require(value == b[key], f"changed {key} at step {a['step']}")
    return len(control)


def ledger(values):
    require(all(BASE.number(x) and x >= 0 for x in values), "invalid material quantity")
    initial, final, injected, withdrawn, fuel = values
    residual = math.fsum([final, -initial, -injected, withdrawn, fuel])
    scale = max(initial, final, injected + withdrawn + fuel)
    require(abs(residual) <= SPEC["transport_relative_balance"]*scale, "material imbalance")
    return residual


def material(rows):
    previous = None
    ledgers = []
    step_mass, step_moles = [], []
    for r in rows:
        b = r["balance"]
        require(BASE.number(r["stored_kg"]) and r["stored_kg"] == b["final_mass_kg"]
                and 0 < r["tracked_kg"] <= r["stored_kg"]
                and abs(r["stored_kg"]-r["linepack_kg"]) <= SPEC["transport_relative_balance"]*r["stored_kg"],
                "inventory outside transport ledger")
        require(all(len(b[k+"_moles"]) == 21 for k in KEYS), "constituent coverage")
        if previous is not None:
            require(all(b["initial_"+field] == previous["final_"+field] for field in ("mass_kg", "moles")),
                    "discontinuous material ledger")
        previous = b
        current = [[b[k+"_mass_kg"] for k in KEYS], *zip(*(b[k+"_moles"] for k in KEYS))]
        step_mass.append(abs(ledger(current[0])))
        step_moles.extend(abs(ledger(x)) for x in current[1:])
        ledgers.append(current)
    totals = []
    for group in zip(*ledgers):
        totals.append(ledger([group[0][0], group[-1][1],
                              *(math.fsum(item[i] for item in group) for i in [2, 3, 4])]))
    return dict(max_step_mass_kg=max(step_mass), max_step_component_mol=max(step_moles),
                cumulative_mass_kg=totals[0], max_cumulative_component_mol=max(map(abs, totals[1:])),
                max_stock_gap_kg=max(abs(r["stored_kg"]-r["linepack_kg"]) for r in rows))


def read_reserve(data):
    expected = dict(inputs=BASE.INPUTS, policy=SPEC["policy"], protocol_sha256=SHA)
    return read_records(data, LIBTEST, b"C05R", expected)


def read_records(data, libtest, marker, expected):
    rows = []
    header = end = None
    for line in data.splitlines():
        if line.startswith(libtest + marker + b"-BEGIN "):
            line = line.removeprefix(libtest)
        if not line.startswith(b"C05"):
            continue
        tag, _, payload = line.partition(b" ")
        record = json.loads(payload)
        require(isinstance(record, dict), "invalid row")
        if tag == marker + b"-BEGIN" and header is None:
            header = record
        elif tag == marker and header and end is None:
            rows.append(record)
        elif tag == marker + b"-END" and rows and end is None:
            end = record
        else:
            raise ValueError("unexpected record")
    require(header == expected, "inputs or policy")
    require(rows, "missing steps")
    return rows, end


def check_steps(rows):
    last = elapsed = residual = 0.
    hours = set()
    for i, row in enumerate(rows, 1):
        t = row["t_s"]
        require(BASE.integer(row["step"], 1) and row["step"] == i and BASE.number(t)
                and last < t <= last + SPEC["max_step_s"] + 1e-8 and t <= 86400, "step sequence")
        require(row["reduced"] is True and row["node_count"] == 4197
                and type(row["detailed"]) is bool, "scenario")
        require(BASE.number(row["elapsed_s"]) and row["elapsed_s"] > 0 and row["elapsed_s"] >= elapsed
                and BASE.integer(row["rss_peak_kib"], 1), "time or RSS")
        require(BASE.integer(row["outside"]) and row["outside"] <= 4197
                and len(row["outside_sha256"]) == 64 and len(bytes.fromhex(row["outside_sha256"])) == 32
                and (row["worst_pa"] < 0 if row["outside"] else row["worst_pa"] == 0), "pressure limits")
        require(all(BASE.number(row[k]) for k in ("worst_pa", "min_pa", "max_pa", "step_kg",
                                                  "cumulative_kg", "linepack_kg"))
                and 0 < row["min_pa"] <= row["max_pa"] and row["linepack_kg"] > 0, "observations")
        residual += row["step_kg"]
        require(row["cumulative_kg"] == residual, "cumulative hydraulic balance")
        if row["detailed"] and t in BASE.HOURS:
            hours.add(t)
        last, elapsed = t, row["elapsed_s"]
    return len(hours)


def common(other, rows):
    result = BASE.compare(other, rows)
    if result["hours"]:
        result["control"] = result.pop("raw")
        result["reserve"] = result.pop("reduced")
    return result


def audit(candidate, control, raw=None):
    """Each input directory contains the original proof.log and unmodified process status."""
    return evaluate(candidate, control, raw, read_reserve, SHA)


def evaluate(candidate, control, raw, reader, protocol_sha):
    code = int((candidate / "status").read_text())
    data = (candidate / "proof.log").read_bytes()
    rows, end = reader(data)
    hours = check_steps(rows)
    observed = [check_columns(r) for r in rows]
    touched = [r for r in rows if TRACKED in r["extra"]]
    result = dict(protocol_sha256=protocol_sha, log_sha256=hashlib.sha256(data).hexdigest(),
                  exit_code=code, accepted=len(rows), hours=hours, last_s=rows[-1]["t_s"],
                  elapsed_s=rows[-1]["elapsed_s"], cumulative_kg=rows[-1]["cumulative_kg"],
                  max_step_kg=max(abs(r["step_kg"]) for r in rows),
                  peak_parcels=max(r["parcels"] for r in rows),
                  max_per_pipe=max(r["max_per_pipe"] for r in rows),
                  peak_shared=max(observed), peak_tracked=max(r["tracked"] for r in rows),
                  first_tracked_extra_s=touched[0]["t_s"] if touched else None,
                  users=sorted({pipe for r in rows for pipe in r["extra"]}),
                  peak_rss_kib_at_steps=max(r["rss_peak_kib"] for r in rows),
                  max_outside=max(r["outside"] for r in rows), worst_pa=min(r["worst_pa"] for r in rows),
                  min_pa=min(r["min_pa"] for r in rows), max_pa=max(r["max_pa"] for r in rows),
                  outside_node_steps=sum(r["outside"] for r in rows))
    result["pressure_violation"] = result["max_outside"] > 0
    errors = []
    if code != 0 or hours != SPEC["hourly_details"] or rows[-1]["t_s"] != 86400:
        errors.append("failed or incomplete run")
    if abs(result["cumulative_kg"]) > SPEC["hydraulic_day_balance_kg"]:
        errors.append("hydraulic mass balance")
    if not touched:
        errors.append("no demonstrated use of shared capacity on tracked pipe")
    if (not end or any(end.get(k) != result[k] for k in ("accepted", "hours", "cumulative_kg", "peak_parcels"))
            or end["cells"] != SPEC["mesh_cells"] or not BASE.integer(end["stages"], len(rows))
            or not all(BASE.integer(end[k]) for k in ("rejected", "reductions"))
            or not all(BASE.number(end[k]) and end[k] > 0 for k in ("initializer_s", "integration_s"))):
        errors.append("missing or inconsistent final report")
    else:
        result["report"] = end
    ref, before = BASE.audit(control / "proof.log", int((control / "status").read_text()), True)
    frozen = hashlib.sha256(json.dumps([comparable(r) for r in before],
                            sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    require(frozen == CONTROL_OBSERVATIONS and ref["last_s"] == SPEC["prefix_s"]
            and len(before) == SPEC["prefix_steps"] and ref["exit_code"] == 101
            and ref.get("policy") == BASE.POLICY and b"pipe_1213: limit of 256 parcels reached without an admissible inlet merge"
            in (control / "proof.log").read_bytes(), "wrong reference")
    result["control_sha256"] = ref["log_sha256"]
    result["original_control"] = ref["log_sha256"] == SPEC["control_log_sha256"]
    result["common_256"] = common(before, rows)
    for check, key in [(lambda: prefix(before, rows), "identical_prefix_steps"), (lambda: material(rows), "material")]:
        try:
            result[key] = check()
        except ValueError as exc:
            errors.append(str(exc))
    if raw is not None:
        raw_report, samples = BASE.audit(raw / "proof.log", int((raw / "status").read_text()), False)
        result["raw"] = raw_report
        if raw_report.get("inputs") == BASE.INPUTS:
            result["common_raw"] = common(samples, rows)
    result["errors"] = errors
    result["reserve_pass"] = not errors
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("control", type=Path)
    parser.add_argument("--raw", type=Path)
    args = parser.parse_args()
    try:
        BASE.preflight(args.corpus)
        summary = audit(args.candidate, args.control, args.raw)
    except (ValueError, KeyError, TypeError, IndexError, OSError, OverflowError) as exc:
        summary = {"reserve_pass": False, "errors": [str(exc)]}
    print(json.dumps(summary, indent=2, allow_nan=False))
    raise SystemExit(0 if summary["reserve_pass"] else 1)
