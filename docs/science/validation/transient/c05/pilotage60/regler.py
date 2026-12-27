"""Le pilote Rust propose la prochaine journée. Python exécute et vérifie les traces."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from controle import Bench, bank, require
from corridor import TRAJECTORIES, trajectory

FREEZE = 82800


def parameters(start):
    return dict(initial_delta_pa=start, min_delta_pa=start, max_delta_pa=0.,
                frozen_until_s=FREEZE, horizon_s=86400, max_step_s=75, fine_step_s=37.5,
                stock_tolerance_kg=0.05, fine_tolerance_kg=1., balance_tolerance_kg=1e-7,
                max_iterations=4, history=[])


def observe(day, row, command):
    steps = day["steps"]
    prefix = [s for s in steps if s["t_s"] <= FREEZE]
    require(prefix and prefix[-1]["t_s"] == FREEZE and len(prefix) < len(steps), "gel à 23 h")
    after = [s["t_s"] for s in steps[len(prefix)-1:]]
    duration = max(b-a for a, b in zip(after, after[1:]))
    return dict(**command, opening_stock_kg=row["initial_mass_kg"],
                stock_change_kg=row["stock_change_kg"], max_balance_error_kg=row["balance_kg"],
                limits_ok=row["gates"]["limits_and_mass"], last_time_s=steps[-1]["t_s"],
                max_step_after_freeze_s=duration, origin_sha256=day["origin_sha256"],
                frozen_prefix_sha256=bank.fingerprint(prefix),
                trajectory_sha256=trajectory(day))


def replay(binary, directory, program, path, grid):
    seeds = directory / "reference/s2/inputs"
    env = {k: v for k, v in os.environ.items()
           if k not in ("REPRISE", "INDICATEURS", "PAS_LOCAL", "SELECTION", "SAUVEGARDE")}
    env.update(STOCKAGE="thermal_relaxation", PAS_MAX=str(grid), CLASSES="intermediaire")
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        target = Path(tmp) / path.name
        actions = Path(tmp) / "actions.json"
        actions.write_text(json.dumps(program, allow_nan=False))
        subprocess.run([binary, "--nomination", "nomination_hot_1590.scn",
                        seeds / "i1590.json", seeds / "i1590-seed.json", target,
                        "-", "jour-strict", actions], check=True, env=env)
        os.link(target, path)


def advance(controller, request):
    result = subprocess.run([controller], input=json.dumps(request, allow_nan=False),
                            stdout=subprocess.PIPE, text=True)
    require(result.returncode in (0, 1), "historique invalide ou pilote indisponible")
    decision = json.loads(result.stdout)
    require(bool(decision["reason"]) == bool(result.returncode), "verdict incohérent")
    return decision


def campaign(archive, directory, controller, binary=None):
    bench = Bench(archive, directory)
    if binary:
        require(archive.samefile("dat"), "lancer depuis back avec les mêmes données")
    request = parameters(bench.actions[-1]["delta_pa"])
    runs = {}
    while True:
        decision = advance(controller, request)
        command = decision["next"]
        if not command:
            return dict(request=request, runs=runs, decision=decision)
        index = len(request["history"])
        stage = command["stage"]
        name = {0: "base75", 1: "probe75"}.get(index, f"{index:02d}-{stage}")
        path = directory / (name + ".json")
        print(name, command, file=sys.stderr, flush=True)
        actions = bench.actions[:-1] + [dict(bench.actions[-1], delta_pa=command["delta_pa"])]
        grid = command["max_step_s"]
        if not path.exists():
            require(binary, f"journée manquante {name}")
            replay(binary, directory, actions, path, grid)
        doc = json.loads(path.read_bytes())
        row, _ = bench.audit(doc, grid, actions)
        item = observe(doc["day"], row, command)
        if not index:
            require(item["trajectory_sha256"] == TRAJECTORIES["milieu75"], "témoin différent")
        request["history"].append(item)
        print(name, item["stock_change_kg"], file=sys.stderr, flush=True)
        runs[name] = dict(sha256=bank.digest(path), schedule=doc["day"]["schedule_sha256"],
                          **{k: row[k] for k in ("elapsed_s", "observed_steps", "rejected",
                             "hourly_nodes_checked", "flow_samples_checked", "gates")})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("controller", type=Path)
    parser.add_argument("--simulate", type=Path, help="exécuter aussi les journées manquantes")
    args = parser.parse_args()
    result = campaign(args.archive, args.directory, args.controller.resolve(),
                      args.simulate.resolve() if args.simulate else None)
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(0 if result["decision"]["verified"] else 1)
