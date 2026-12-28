"""Rejouer les sondes du lot 60 depuis 23 h, puis confirmer et affiner à froid."""
import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
PILOT = HERE.parent / "pilotage60"
sys.path.insert(0, str(PILOT))
from regler import Bench, FREEZE, TRAJECTORIES, advance, bank, observe, parameters, replay, require

PREFIX = 1126
TRIALS = ("probe", "proposal")


def start(stack, binary, directory, program, parallel=False):
    tmp = Path(stack.enter_context(tempfile.TemporaryDirectory(dir=directory)))
    seeds = directory / "reference/s2/inputs"
    actions, result = tmp / "actions.json", tmp / "day.json"
    actions.write_text(json.dumps(program, allow_nan=False))
    env = dict(os.environ, STOCKAGE="thermal_relaxation", PAS_MAX="75", CLASSES="intermediaire")
    if parallel:
        env["GAZFLOW_MAX_CONCURRENT_SIMULATIONS"] = "1"
    proc = stack.enter_context(subprocess.Popen(
        [binary, "--nomination", "nomination_hot_1590.scn", seeds / "i1590.json",
         seeds / "i1590-seed.json", result, "-", "jour-strict", actions],
        env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True))
    return proc, result


def stream(session, baseline, program, path):
    proc, result = session
    if not baseline:
        proc.stdin.write(json.dumps(program, allow_nan=False) + "\n")
        proc.stdin.flush()
    require(proc.stdout.readline() == "ready\n", "journée interrompue")
    # Retirer le lien temporaire avant la prochaine écriture du simulateur.
    os.link(result, path)
    result.unlink()


def verify_work(stage, day, work, baseline):
    report = day["report"]
    if stage in ("confirmation", "fine"):
        require(work is None, "rejeu froid requis")
        return 0, report["stages"]
    require(stage in TRIALS + ("baseline",) and work is not None, "étape inattendue")
    reused = work["reused_steps"]
    solved = work["solved_stages"]
    require(type(reused) is int and reused in (0, PREFIX)
            and type(solved) is int and solved > 0, "compteurs invalides")
    require((stage in TRIALS or not reused) and report["accepted"] > PREFIX, "origine invalide")
    steps = day["steps"]
    require(steps[PREFIX-1]["t_s"] == FREEZE < steps[PREFIX]["t_s"], "coupure invalide")
    point = work["checkpoint"]
    if point is not None:
        require(point["accepted"] == PREFIX and point["time_s"] == FREEZE
                and 0 <= point["rejected"] <= report["rejected"]
                and PREFIX <= point["stages"] < report["stages"]
                and point["last_step_s"] == FREEZE - steps[PREFIX-2]["t_s"]
                and point["proposed_s"] == steps[PREFIX]["t_s"] - FREEZE,
                "état du contrôleur incohérent")
        for digest in (work["inputs_sha256"], point["sha256"]):
            require(len(digest) == 64 and len(bytes.fromhex(digest)) == 32, "empreinte invalide")
    if reused:
        require(point is not None and point == baseline["checkpoint"]
                and work["inputs_sha256"] == baseline["inputs_sha256"], "reprise incompatible")
    require(solved == report["stages"] - (point["stages"] if reused else 0), "étages comptés")
    return reused, solved


def campaign(archive, directory, controller, binary=None, cold=None, parallel=False):
    started = time.monotonic()
    if parallel:
        from froid62 import ColdPair, budget
        require(binary is not None, "la vérification parallèle requiert les deux lanceurs")
        ids = budget()
    bench = Bench(archive, directory)
    if binary:
        require(cold and archive.samefile("dat"), "données ou simulateur froid manquants")
        require(not binary.samefile(cold), "deux lanceurs distincts requis")
        for name in ("REPRISE", "INDICATEURS", "PAS_LOCAL", "SELECTION", "SAUVEGARDE"):
            require(name not in os.environ, f"environnement incompatible {name}")
    request = parameters(bench.actions[-1]["delta_pa"])
    runs = {}
    session = baseline = pair = None
    with ExitStack() as stack:
        while True:
            decision = advance(controller, request)
            command = decision["next"]
            if not command:
                break
            stage, grid = command["stage"], command["max_step_s"]
            index = len(request["history"])
            name = {0: "base75", 1: "probe75"}.get(index, f"{index:02d}-{stage}")
            path = directory / (name + ".json")
            program = bench.actions[:-1] + [dict(bench.actions[-1], delta_pa=command["delta_pa"])]
            print(name, command, file=sys.stderr, flush=True)
            if binary:
                require(not path.exists(), f"trace existante {name}")
                if pair:
                    require(stage == "fine", "grille fine attendue après confirmation")
                if stage in TRIALS + ("baseline",):
                    require(grid == 75, "grille de réglage")
                    if stage == "baseline":
                        session = start(stack, binary, directory, program, parallel)
                    stream(session, stage == "baseline", program, path)
                else:
                    if session:
                        proc = session[0]
                        stack.close()
                        require(proc.returncode == 0, "fin de session")
                        session = None
                    if parallel:
                        if pair is None:
                            pair = ColdPair(stack, ids, cold, directory, program, decision, request)
                        pair.publish(decision, program, path)
                    else:
                        replay(cold, directory, program, path, grid)
            doc = json.loads(path.read_bytes())
            row, _ = bench.audit(doc, grid, program)
            day = doc["day"]
            item = observe(day, row, command)
            work = doc.get("work62")
            if not index:
                require(item["trajectory_sha256"] == TRAJECTORIES["milieu75"], "témoin différent")
                baseline = work
            elif stage in TRIALS:
                require(item["frozen_prefix_sha256"] == request["history"][0]["frozen_prefix_sha256"],
                        "préfixe observé modifié")
            reused, solved = verify_work(stage, day, work, baseline)
            request["history"].append(item)
            print(name, item["stock_change_kg"], "kg", reused, "pas repris", file=sys.stderr, flush=True)
            runs[name] = dict(sha256=bank.digest(path), schedule=day["schedule_sha256"],
                              work=work, reused_steps=reused, solved_stages=solved,
                              **{k: row[k] for k in ("elapsed_s", "observed_steps", "rejected",
                                 "stages", "hourly_nodes_checked", "flow_samples_checked",
                                 "peak_rss_kib", "balance_kg")})
    wall = time.monotonic() - started if binary else None
    # Comparaison a posteriori. Aucune commande ni pente n'est tirée de l'archive.
    witness = json.loads((PILOT / "stock.json").read_bytes())
    same = request == witness["request"] and decision == witness["decision"]
    reused = sum(r["reused_steps"] for r in runs.values())
    total = sum(r["observed_steps"] for r in runs.values())
    elapsed = sum(r["elapsed_s"] for r in runs.values())
    result = dict(request=request, runs=runs, decision=decision, matches_stock60=same,
                reused_steps=reused, computed_steps=total-reused,
                solved_stages=sum(r["solved_stages"] for r in runs.values()),
                integration_s=elapsed, wall_s=wall,
                executables={p.name: bank.digest(p) for p in (controller, binary, cold)} if binary else None,
                qualified=decision["verified"] and same and reused == 5 * PREFIX)
    if parallel and decision["verified"]:
        require(pair is not None, "journées froides absentes")
        result["parallel_verification"] = pair.evidence()
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("controller", type=Path)
    parser.add_argument("--simulate", type=Path)
    parser.add_argument("--cold", type=Path)
    parser.add_argument("--parallel-verification", action="store_true",
                        help="anticiper la grille fine sur un second CPU réservé")
    args = parser.parse_args()
    require(bool(args.simulate) == bool(args.cold), "deux lanceurs ou relecture seule")
    result = campaign(args.archive, args.directory, args.controller.resolve(),
                      args.simulate.resolve() if args.simulate else None,
                      args.cold.resolve() if args.cold else None, args.parallel_verification)
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(0 if result["qualified"] else 1)
