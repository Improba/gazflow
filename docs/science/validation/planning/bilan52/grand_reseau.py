"""Contrôler la journée ajustée de 4 197 nœuds, à programme inchangé."""
import json
from pathlib import Path
import sys

CASE = Path(__file__).resolve().parents[2] / "transient/c05/nomination50"
sys.path.insert(0, str(CASE))
from precision import inspect, read, tuned


def verifier(base, modified):
    reference = read(base / "adjusted.json")
    actual = read(modified / "adjusted.json")
    commands = tuned(read(base / "strict.json"))
    before, after = [inspect(reference, doc, commands) for doc in (reference, actual)]
    for key in ("actions", "initial_mass_kg", "report", "schedule_sha256", "solver"):
        assert reference["day"][key] == actual["day"][key], key
    balances = {"net_boundary_kg", "step_balance_kg", "cumulative_balance_kg"}
    for left, right in zip(reference["day"]["steps"], actual["day"]["steps"], strict=True):
        assert left.keys() == right.keys()
        for key in left.keys() - balances:
            assert left[key] == right[key], (key, left["t_s"])
    assert before["study_pass"] and after["study_pass"]
    assert abs(after["stock_change_kg"]) < 1
    assert after["observed_steps"] == after["original_below_minimum_1"] == 324
    assert after["original_high_nodes"] == [38, 38]
    keep = ("observed_steps", "rejected", "steps_outside_pressure", "original_below_minimum_1",
            "original_high_nodes", "elapsed_s", "stock_change_kg", "final_balance_kg",
            "recomputed_final_balance_kg", "recomputed_max_balance_kg", "study_pass")
    return {name: {key: run[key] for key in keep}
            for name, run in (("avant", before), ("apres", after))}


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Les assertions sont nécessaires")
    print(json.dumps(verifier(*map(Path, sys.argv[1:])), indent=2))
