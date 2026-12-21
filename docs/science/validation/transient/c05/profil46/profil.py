"""Audit the measured 4197 pilot day and sum inclusive wall times by trial outcome."""
import json
from pathlib import Path
import sys

PILOT = Path(__file__).resolve().parent.parent / "pilotage42"
sys.path.insert(0, str(PILOT))
from stocks import compare, read

PREFIX = "PROFIL46 "
STAGES = {"tr_bdf2": 2, "implicit_euler": 1}


def validate(rows, day):
    report = day["report"]
    current = 0
    ends = []
    for i, row in enumerate(rows, 1):
        if row["start_s"] != current or not current < row["end_s"] <= report["last_s"]:
            raise ValueError(f"Tentative {i}, chronologie incohérente")
        if row["outcome"] == "accepted":
            current = row["end_s"]
            ends.append(current)
        elif row["outcome"] != "mode_change":
            raise ValueError(f"Tentative {i}, autre motif que le changement de mode")
        n = STAGES[row["method"]]
        costs = row["costs"]
        advances = 2 * n - 1
        fronts = costs["front"][0]
        mixes = fronts + advances  # Includes the final sample of each advance.
        expected = dict(newton_total=n, preparation=n, results=n, history=n, state=n,
                        transport=1, advance=advances, inventory=2 * advances,
                        transport_factorization=advances, transport_symbolic=advances,
                        exchange=fronts, move_parcels=fronts, mix_total=mixes,
                        mix_check=mixes, mix_fields=mixes, transport_linear_solve=11 * mixes)
        if (row["scheduled_stages"] != n or row["reason"] is not None
                or any(costs[k][0] != v for k, v in expected.items())):
            raise ValueError(f"Tentative {i}, décompte incomplet")
        if any(calls < 1 or not 0 <= ns <= row["trial_ns"] for calls, ns in costs.values()):
            raise ValueError(f"Tentative {i}, durée ou compteur impossible")
        # Sibling timers are disjoint. The front and mix timers overlap.
        for limit, phases in [
            (row["trial_ns"], ("transport", "newton_total", "preparation", "history",
                                "state", "results")),
            (costs["newton_total"][1], ("newton_assembly", "newton_factorization",
                                       "newton_linear_solve", "newton_symbolic")),
            (costs["transport"][1], ("advance",)),
            (costs["advance"][1], ("mix_total", "move_parcels", "exchange", "inventory")),
            (costs["mix_total"][1], ("mix_fields", "mix_check")),
            (costs["mix_fields"][1], ("transport_factorization", "transport_linear_solve",
                                      "transport_symbolic")),
        ]:
            if sum(costs.get(k, (0, 0))[1] for k in phases) > limit:
                raise ValueError(f"Tentative {i}, durées cumulées impossibles")
    if (ends != [step["t_s"] for step in day["steps"]]
            or len(ends) != report["accepted"] or len(rows) - len(ends) != report["rejected"]
            or sum(r["scheduled_stages"] for r in rows) != report["stages"]
            or sum(r["trial_ns"] for r in rows) > day["elapsed_s"] * 1e9):
        raise ValueError("Écart au rapport de la journée")


def aggregate(rows):
    keys = sorted({key for row in rows for key in row["costs"]})
    phases = {}
    for key in keys:
        observations = [row["costs"][key] for row in rows if key in row["costs"]]
        phases[key] = dict(calls=sum(c for c, _ in observations),
                           seconds=sum(ns for _, ns in observations) / 1e9)
    return dict(trials=len(rows), seconds=sum(r["trial_ns"] for r in rows) / 1e9,
                phases=phases)


def review(log, export):
    target = read(PILOT / "stocks.json")
    doc = read(export)
    if compare(doc) != target:
        raise ValueError("Écart à la journée publique ou aux stocks compensés")
    rows = [json.loads(line[len(PREFIX):]) for line in log.read_text().splitlines()
            if line.startswith(PREFIX)]
    validate(rows, doc["day"])
    return dict(normalized_sha256=target["normalized_sha256"],
                elapsed_s=doc["day"]["elapsed_s"], total=aggregate(rows),
                accepted=aggregate([r for r in rows if r["outcome"] == "accepted"]),
                mode_change=aggregate([r for r in rows if r["outcome"] == "mode_change"]))


if __name__ == "__main__":
    print(json.dumps(review(*map(Path, sys.argv[1:])), indent=2, allow_nan=False))
