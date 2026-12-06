"""Replay the two demo nominations and the full GasLib studies in the back container."""
import argparse
import json
from pathlib import Path
import subprocess


def evaluate(binary, case, anchor=None, fuel="fixed", published_only=False):
    command = [str(binary), str(case)]
    if anchor:
        command.extend(["--anchor", anchor])
    if published_only:
        command.append("--published-only")
    raw = json.loads(subprocess.check_output(command))
    report = raw["report"]
    outcome = report["outcome"]
    requested = report["nomination"]
    attempts = report["attempts"]
    assert outcome["verdict"] == "infeasible" or attempts and attempts[-1]["verified"] == (outcome["verdict"] == "feasible"), "attempt log must end with the verified configuration"
    assert all(a["reason"] for a in attempts if not a["verified"])
    assert all("choices" in a for a in attempts), "every attempt records its decision of each group"
    assert requested["anchor_id"] == raw["anchor"]
    # The fuel semantics is explicit in the report: demos stay balanced (fixed), published GasLib
    # nominations let the anchor cover the fuel of the stations.
    assert report["optimizer"]["fuel"] == fuel, f"expected the {fuel} anchor semantics"
    if outcome["verdict"] == "feasible":
        point = outcome["evidence"]
        out_of_service = {node for zone in report["out_of_service"] for node in zone}
        references = report["replay_references"]
        assert point["out_of_service"] == report["out_of_service"]
        assert point["replay_references"] == references and raw["anchor"] in references
        assert not out_of_service.intersection(references)
        assert set(point["boundaries"]) == set(requested["boundaries"]) - out_of_service
        assert {node for node, row in point["boundaries"].items() if row["pressure_anchor"]} == references.keys() & point["boundaries"].keys()
        eps = report["optimizer"]["tolerance"]["mass_kg_s"]
        account = point["fuel"]
        assert account["allowance"] == fuel
        # The anchor may exceed its nomination only by the fuel of the stations, never otherwise.
        allowance = account["station_fuel_kg_s"] if fuel == "anchor_covers_fuel" else 0.0
        assert account["anchor_excess_kg_s"] <= allowance + eps
        for node, row in point["boundaries"].items():
            bounds = row["nominated_injection_kg_s"]
            actual = row["delivered_injection_kg_s"]
            extra = allowance if node == raw["anchor"] else 0.0
            assert bounds.get("min", float("-inf")) - eps <= actual <= bounds.get("max", float("inf")) + extra + eps
        assert all(m["value_si"] >= -m["tolerance_si"] for m in point["margins"])
    elif outcome["verdict"] == "not_found":
        assert outcome["evidence"]["diagnostics"]
    else:
        assert outcome["verdict"] == "infeasible" and outcome["evidence"]["reason"]
    print(raw["nomination"], raw["anchor"], outcome["verdict"], flush=True)
    return raw, outcome["verdict"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="nominated_study executable (default: debug build)")
    args = parser.parse_args()
    base = Path(__file__).resolve().parents[1]
    cases = base/"docs/science/validation/nominations"
    binary = args.binary or base/"back/target/debug/examples/nominated_study"
    for study, mode in [("jour", "forced_bypass"), ("pointe", "in_service")]:
        for anchor in ("entry01", "entry02"):
            raw, verdict = evaluate(binary, cases/f"gaslib11-{study}.json", anchor)
            assert verdict == "feasible", f"{study} demo lost its verified point with {anchor}"
            assert raw["report"]["nonlinear_attempts"] <= 2, f"{study} witness should rank in the first two trials"
            point = raw["report"]["outcome"]["evidence"]
            stations = point["controls"]["stations"]
            assert len(stations) == 2 and all(s["command"] == mode for s in stations.values())
            assert set(point["replay_references"]) == {anchor} and not point["out_of_service"]
    cover = "anchor_covers_fuel"
    assert evaluate(binary, cases/"gaslib40.json", fuel=cover)[1] == "feasible", "lost independently verified GasLib-40 witness"
    # Real status of the two published nominations: no verified point (see the nominations README
    # and the feasibility note). A verified point would be an improvement to record, not an error.
    raw, verdict = evaluate(binary, cases/"gaslib135.json", fuel=cover)
    assert verdict == "not_found", "gaslib135 status changed: update the nominations README"
    raw, verdict = evaluate(binary, cases/"gaslib582.json", fuel=cover, published_only=True)
    assert verdict == "not_found", "gaslib582 status changed: update the nominations README"
    # The whole .cdf is explored: every combination of its two decision groups (4 x 19 = 76).
    report = raw["report"]
    assert set(raw["decisions"]["groups"]) == {"dG_1", "dG_2"} and raw["decisions"]["combinations"] == 76
    assert report["examined"] == 76 and not report["configurations_remaining"]
    assert 0 < report["nonlinear_attempts"] <= 76
    assert all(set(a["choices"]) == {"dG_1", "dG_2"} for a in report["attempts"])
    assert all(
        "positive fixed regulator loss requires a reference flow" not in (a["reason"] or "")
        for a in report["attempts"]
    ), "an active GasLib regulator must assemble without a loss calibration point"


if __name__ == "__main__":
    main()
