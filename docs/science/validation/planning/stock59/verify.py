"""Reproduce the two-source experiment through the installed command, without Cargo."""
import copy
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys

CASE = Path(__file__).with_name("case.json")
OPENING_KG = 2 * math.pi * 0.25**2 * 1000 * 5_000_000 / (500 * 300)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def near(value, expected, tolerance=1e-7):
    require(abs(value - expected) <= tolerance, f"{value} != {expected} +/- {tolerance}")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def profiles(study):
    return study["boundary_profiles"]["mass_injection_kg_s"]


def run(binary, data, accepted):
    process = subprocess.run(
        [binary, "stock", "-"], input=data, capture_output=True, check=False
    )
    require(
        process.returncode == (0 if accepted else 3),
        (process.returncode, process.stderr.decode(), process.stdout.decode()),
    )
    result = json.loads(process.stdout)
    require(result["accepted"] is accepted, "unexpected verification verdict")
    require(result["input_sha256"] == hashlib.sha256(data).hexdigest(), "input hash")
    return result


def inspect(binary, data, target, baseline, euler=False):
    case = json.loads(data)
    outcome = run(binary, data, not euler)
    plan = outcome["planning"]
    witness = plan["trials"][0]
    coarse = plan["trials"][plan["verified"]]
    fine = outcome["verification"]
    program = plan["program"]
    near(witness["stock_error_kg"], baseline)
    require(coarse["values"] == fine["values"], "retuning on the second grid")
    expected_stamp = copy.deepcopy(coarse["stamp"])
    expected_stamp["solver_options"]["step_control"]["max_seconds"] = 5
    require(expected_stamp == fine["stamp"], "changed model, mesh, network or commands")
    require(witness["admissible"], "invalid baseline")
    expected = copy.deepcopy(profiles(case["template"]))
    for source, value, predicted in zip("AB", coarse["values"], target, strict=True):
        near(value, predicted, 0.0002)
        expected[source]["points"][-1]["value"] = value
    require(profiles(program) == expected, "changed demand or prefix")
    require(abs(coarse["stock_error_kg"]) < 0.01, "coarse terminal stock")
    require(coarse["frozen_prefix_sha256"] == witness["frozen_prefix_sha256"], "prefix")
    q = sum(coarse["values"]) + expected["C"]["points"][-1]["value"]
    rows = []
    for trial, step in [(coarse, 10), (fine, 5)]:
        require(trial["admissible"], "failed hydraulic checks")
        near(trial["max_step_s"], step)
        near(trial["max_step_after_freeze_s"], step)
        near(trial["last_accepted_time_s"], 180)
        near(trial["frozen_prefix_steps"] * step, 60)
        near(trial["accepted_steps"] * step, 180)
        near(trial["opening_stock_kg"], OPENING_KG)
        near(trial["terminal_stock_kg"] - OPENING_KG, trial["stock_error_kg"])
        predicted = -45 + (60 + step / 2) * q if euler else 60 * q
        near(trial["stock_error_kg"], predicted)
        require(0 <= trial["max_balance_error_kg"] <= 1e-7, "balance")
        require(len(trial["frozen_prefix_sha256"]) == 64, "missing prefix")
        for field in ("pressure_margin_pa", "flow_margin_kg_s"):
            require(trial[field]["value_si"] >= 0, field)
        rows.append({key: trial[key] for key in (
            "accepted_steps", "max_step_s", "max_step_after_freeze_s",
            "opening_stock_kg", "terminal_stock_kg",
            "stock_error_kg", "max_balance_error_kg", "frozen_prefix_sha256",
            "pressure_margin_pa", "flow_margin_kg_s",
        )})
    if euler:
        near(fine["stock_error_kg"], -45 / 26, 0.01)
        require(bool(fine["reason"]), "missing independent refusal")
    else:
        require(abs(fine["stock_error_kg"]) < 0.01, "fine terminal stock")
    return program, {
        "input_sha256": outcome["input_sha256"],
        "network_sha256": coarse["stamp"]["network_sha256"],
        "boundaries_sha256": coarse["stamp"]["boundaries_sha256"],
        "accepted": outcome["accepted"],
        "reason": outcome.get("reason"),
        "trials": len(plan["trials"]),
        "initial_error_kg": witness["stock_error_kg"],
        "terminal_sources_kg_s": coarse["values"],
        "replays": rows,
    }


def encode(case):
    return json.dumps(case, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def main(binary):
    original = CASE.read_bytes()
    program, initial = inspect(binary, original, (1.75, 1.25), -60)
    revised = json.loads(original)
    revised["previous_program"] = program
    revised["template"] = copy.deepcopy(program)
    profiles(revised["template"])["C"]["points"][-1]["value"] = -3.5
    error = 60 * (sum(initial["terminal_sources_kg_s"]) - 3.5)
    _, second = inspect(binary, encode(revised), (2.125, 1.375), error)
    for before, after in zip(initial["replays"], second["replays"], strict=True):
        require(before["frozen_prefix_sha256"] == after["frozen_prefix_sha256"], "history")
    euler = json.loads(original)
    euler["template"]["solver_options"]["integrator"] = "implicit_euler"
    profiles(euler["template"])["C"]["points"][1]["value"] = -2.5
    _, veto = inspect(binary, encode(euler), (1 + 16.5 / 13, 1 + 5.5 / 13), -110, True)
    print(json.dumps({
        "binary_sha256": digest(binary), "case_sha256": digest(CASE),
        "nominal": initial, "replanned": second, "euler": veto,
    }, ensure_ascii=False, indent=2, allow_nan=False))


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(strict=True))
