"""Transférer, sans la corriger, la commande obtenue à classes uniformes."""
import json
from pathlib import Path
import sys

from controle import Bench, bank, choose, gap, require
from regler import FREEZE


def prefix(day):
    return [s for s in day["steps"] if s["t_s"] <= FREEZE]


def retained(directory):
    proof = json.loads((directory / "stock.json").read_bytes())
    decision = proof["decision"]
    require(decision["verified"], "stock non confirmé")
    candidate = proof["request"]["history"][decision["candidate"]]
    require(candidate["stage"] == "proposal", "essai retenu")
    return candidate["delta_pa"], proof


def campaign(archive, directory):
    bench = Bench(archive, directory)
    settings, _ = choose(archive, directory, 24)
    delta, proof = retained(directory)
    actions = bench.actions[:-1] + [dict(bench.actions[-1], delta_pa=delta)]
    runs, fields = {}, {}
    for grid, witness in ((75, "06-confirmation"), (37.5, "07-fine")):
        path = directory / f"combine{grid}.json"
        doc = json.loads(path.read_bytes())
        row, fields[grid] = bench.audit(doc, grid, actions, refinement=settings)
        day = doc["day"]
        ref = json.loads((directory / f"amont{grid}.json").read_bytes())
        bench.audit(ref, grid, bench.actions, refinement=settings)
        require(day["origin_sha256"] == ref["day"]["origin_sha256"]
                and prefix(day) == prefix(ref["day"]) and prefix(day)[-1]["t_s"] == FREEZE,
                "passé altéré à classes locales")
        control = directory / (witness + ".json")
        require(bank.digest(control) == proof["runs"][witness]["sha256"], "témoin de stock")
        uniform, other = bench.audit(json.loads(control.read_bytes()), grid, actions)
        runs[str(grid)] = dict(sha256=bank.digest(path), elapsed_s=row["elapsed_s"],
                               origin_sha256=day["origin_sha256"], schedule=day["schedule_sha256"],
                               prefix_sha256=bank.fingerprint(prefix(day)),
                               steps=row["observed_steps"], balance_kg=row["balance_kg"],
                               stock_change_kg=row["stock_change_kg"],
                               minus_uniform_kg=row["stock_change_kg"]-uniform["stock_change_kg"],
                               width_effect=gap(fields[grid], other), gates=row["gates"])
    temporal = gap(fields[75], fields[37.5])
    passed = (temporal["under_5_pa"] and abs(runs["75"]["stock_change_kg"]) < 0.05
              and all(r["balance_kg"] <= 1e-7 and r["gates"]["limits_and_mass"]
                      and r["gates"]["inventory_within_1kg"] for r in runs.values()))
    return dict(delta_pa=delta, runs=runs, time=temporal, passed=passed)


if __name__ == "__main__":
    result = campaign(Path(sys.argv[1]), Path(sys.argv[2]))
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(0 if result["passed"] else 1)
