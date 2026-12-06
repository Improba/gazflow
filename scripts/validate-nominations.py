"""Replay the two demo nominations and the full GasLib studies in the back container."""
import argparse
import json
from pathlib import Path
import subprocess


def evaluate(binary, case, anchor=None):
    command = [str(binary), str(case)]
    if anchor:
        command.extend(["--anchor", anchor])
    raw = json.loads(subprocess.check_output(command))
    report = raw["report"]
    outcome = report["outcome"]
    requested = report["nomination"]
    attempts = report["attempts"]
    assert outcome["verdict"] == "infeasible" or attempts and attempts[-1]["verified"] == (outcome["verdict"] == "feasible"), "attempt log must end with the verified configuration"
    assert all(a["reason"] for a in attempts if not a["verified"])
    assert requested["anchor_id"] == raw["anchor"]
    if outcome["verdict"] == "feasible":
        point = outcome["evidence"]
        assert set(point["boundaries"]) == set(requested["boundaries"])
        assert [node for node, row in point["boundaries"].items() if row["pressure_anchor"]] == [raw["anchor"]]
        for row in point["boundaries"].values():
            bounds = row["nominated_injection_kg_s"]
            actual = row["delivered_injection_kg_s"]
            eps = report["optimizer"]["tolerance"]["mass_kg_s"]
            assert bounds.get("min", float("-inf")) - eps <= actual <= bounds.get("max", float("inf")) + eps
        assert all(m["value_si"] >= -m["tolerance_si"] for m in point["margins"])
    elif outcome["verdict"] == "not_found":
        assert outcome["evidence"]["diagnostics"]
    else:
        assert outcome["verdict"] == "infeasible" and outcome["evidence"]["reason"]
    print(raw["nomination"], raw["anchor"], outcome["verdict"], flush=True)
    return outcome["verdict"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--full", action="store_true", help="also replay the reconfigured 582-node nomination")
    args = parser.parse_args()
    base = Path(__file__).resolve().parents[1]
    cases = base/"docs/science/validation/nominations"
    binary = base/"back/target/debug/examples/nominated_study"
    day = cases/"gaslib11-jour.json"
    assert evaluate(binary, day) == "feasible", "day demo lost its verified point (both stations in forced bypass)"
    assert evaluate(binary, day, "entry02") == "feasible", "demo depends on the designated anchor"
    peak = cases/"gaslib11-pointe.json"
    assert evaluate(binary, peak) == "feasible", "peak demo lost its verified point (both stations in service)"
    # Open gap: with anchor entry02 the peak demo ends without a verified point ("not_found"), but
    # the replay must report it, never panic; the status is recorded, not forced.
    assert evaluate(binary, peak, "entry02") in {"feasible", "not_found", "infeasible"}
    assert evaluate(binary, cases/"gaslib40.json") == "feasible", "lost independently verified GasLib-40 witness"
    for name in ["gaslib135","gaslib582"] + (["gaslib582-reconfigured"] if args.full else []):
        evaluate(binary, cases/f"{name}.json")


if __name__ == "__main__":
    main()
