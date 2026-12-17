"""Audit C05S independently from the rejected C05R comparison, using the same acceptance rules."""
import hashlib
import json
from pathlib import Path
import sys

import audit_reserve as old

SHA = "7550025ef7ad3a37ca57aeaf96aa3bca279086c61f8a6bbd4504ef710a6b53fb"
LIBTEST = b"test gaslib4197_split_outputs ... "
data = Path(__file__).with_name("split_protocol.json").read_bytes()
old.require(hashlib.sha256(data).hexdigest() == SHA, "C05S protocol SHA")
SPEC = json.loads(data)
old.require(SPEC["parent_protocol_sha256"] == old.SHA, "wrong parent protocol")
HEADER = dict(inputs=old.BASE.INPUTS, policy=old.SPEC["policy"], protocol_sha256=SHA,
              required_endpoints_s=SPEC["required_endpoints_s"])


def read_split(data):
    rows, end = old.read_records(data, LIBTEST, b"C05S", HEADER)
    for step, t in zip(SPEC["required_accepted_steps"], SPEC["required_endpoints_s"], strict=True):
        old.require(len(rows) >= step and rows[step-1]["step"] == step
                    and rows[step-1]["detailed"] is True and rows[step-1]["t_s"] == t,
                    f"missing accepted detailed endpoint step {step} at {t} s")
    old.require(end is not None and end["retained"] == SPEC["retained"], "retained grid")
    return rows, end


def audit(root):
    control, raw = root/"reduced", root/"raw"
    parent = old.audit(root/"reserve", control)
    old.require(parent["log_sha256"] == SPEC["failed_parent_log_sha256"]
                and parent["exit_code"] == 0 and not parent["reserve_pass"]
                and parent["errors"] == ["changed cumulative_kg at step 323"],
                "original reserve refusal not preserved")
    report = old.evaluate(root/"split", control, raw, read_split, SHA)
    report["parent"] = {key: parent[key] for key in
                        ("protocol_sha256","log_sha256","reserve_pass","errors")}
    report["required_endpoints_s"] = SPEC["required_endpoints_s"]
    errors = report["errors"]
    if not (report["original_control"] and report.get("identical_prefix_steps") == 324):
        errors.append("exact original 324-step comparison failed")
    if not (report["raw"]["log_sha256"] == SPEC["raw_log_sha256"]
            and report["raw"]["numerical_pass"] and report["common_raw"]["hours"] == 24):
        errors.append("original raw day missing or incomplete")
    if not (report["first_tracked_extra_s"] and report["first_tracked_extra_s"] > 81225):
        errors.append("expected first use after accepted 256 prefix")
    report["split_pass"] = report.pop("reserve_pass") and not errors
    return report


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: audit_split.py DAT RESULTS_C05")
    try:
        old.BASE.preflight(Path(sys.argv[1]))
        outcome = audit(Path(sys.argv[2]))
    except (ValueError, KeyError, TypeError, IndexError, OSError, OverflowError) as exc:
        outcome = {"split_pass":False, "errors":[str(exc)], "protocol_sha256":SHA}
    print(json.dumps(outcome, indent=2, allow_nan=False))
    sys.exit(0 if outcome["split_pass"] else 1)
