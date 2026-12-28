"""Deux relectures hydrauliques froides, sous une part CPU de deux cœurs."""
import json
import math
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "pilotage60"))
from regler import bank, replay, require


def budget():
    """Contrôler la part réservée par le lanceur Docker avant tout calcul."""
    env = os.environ
    host = float(env.get("GAZFLOW_CPU_HOST_CAPACITY", "0"))
    quota, period = Path("/sys/fs/cgroup/cpu.max").read_text().split()
    ids = sorted(os.sched_getaffinity(0))
    require(math.isfinite(host) and host >= 8 and float(env.get("GAZFLOW_CPU_QUOTA", "0")) == 2
            and quota != "max" and int(quota) == 2 * int(period) > 0 and len(ids) == 2,
            "part Docker de deux CPU et affinité sur deux CPU requises")
    require(env.get("GAZFLOW_MAX_CONCURRENT_SIMULATIONS") == "2"
            and all(env.get(k) == "2" for k in ("GAZFLOW_MAX_THREADS", "RAYON_NUM_THREADS"))
            and all(env.get(k) == "1" for k in ("OMP_NUM_THREADS", "MKL_NUM_THREADS",
                                                "OPENBLAS_NUM_THREADS")),
            "budget du banc de vérification incompatible")
    return ids


def worker(cpu, binary, directory, actions, path, grid):
    """Le sous-processus de simulation hérite d'un seul CPU et d'un seul fil."""
    os.sched_setaffinity(0, {cpu})
    require(os.sched_getaffinity(0) == {cpu}, "affinité de la simulation")
    os.environ.update(RAYON_NUM_THREADS="1", GAZFLOW_MAX_THREADS="1",
                      GAZFLOW_MAX_CONCURRENT_SIMULATIONS="1")
    program = json.loads(actions.read_bytes())
    started = time.monotonic()
    replay(binary, directory, program, path, grid)
    print(json.dumps(dict(cpu=cpu, grid_s=grid, started=started, ended=time.monotonic(),
                          program_sha256=bank.fingerprint(program))), flush=True)


def stop(proc):
    if proc.poll() is None:
        try:
            os.killpg(proc.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
    proc.wait()
    proc.stdout.close()


class ColdPair:
    """Lancer les deux journées, ne publier que celle demandée par le pilote."""

    def __init__(self, stack, ids, binary, directory, program, decision, request):
        command = decision["next"]
        self.candidate = decision["candidate"]
        require(command["stage"] == "confirmation" and command["max_step_s"] == 75
                and request["fine_step_s"] == 37.5 and not decision["reason"]
                and type(self.candidate) is int and 0 <= self.candidate < len(request["history"])
                and request["history"][self.candidate]["delta_pa"] == command["delta_pa"]
                == program[-1]["delta_pa"], "proposition non retenue")
        require(ids == budget(), "part CPU modifiée")
        self.expected = dict(command, stage="fine", max_step_s=request["fine_step_s"])
        self.digest = bank.fingerprint(program)
        tmp = Path(stack.enter_context(tempfile.TemporaryDirectory(dir=directory)))
        (tmp / "reference").symlink_to((directory / "reference").resolve(), target_is_directory=True)
        actions = tmp / "actions.json"
        actions.write_text(json.dumps(program, allow_nan=False))
        self.jobs, self.records = {}, {}
        self.started = time.monotonic()
        for cpu, item in zip(ids, [command, self.expected], strict=True):
            stage, grid = item["stage"], item["max_step_s"]
            path = tmp / (stage + ".json")
            proc = subprocess.Popen([sys.executable, "-B", __file__, str(cpu), binary,
                                     tmp, actions, path, str(grid)],
                                    start_new_session=True, stdout=subprocess.PIPE, text=True)
            stack.callback(stop, proc)
            self.jobs[stage] = (proc, path, cpu)

    def publish(self, decision, program, destination):
        command = decision["next"]
        stage = command["stage"]
        require(not decision["reason"] and decision["candidate"] == self.candidate
                and bank.fingerprint(program) == self.digest, "commande froide modifiée")
        if "confirmation" in self.records:
            require(command == self.expected and "fine" not in self.records,
                    "vérification fine non demandée ou différente")
        else:
            require(stage == "confirmation", "confirmation requise avant la grille fine")
        proc, path, cpu = self.jobs[stage]
        require(proc.wait() == 0, f"calcul froid interrompu à {stage}")
        record = json.loads(proc.stdout.read())
        require(record["cpu"] == cpu and record["grid_s"] == command["max_step_s"]
                and record["program_sha256"] == self.digest, "exécution hors programme")
        record["started"] -= self.started
        record["ended"] -= self.started
        require(0 <= record["started"] < record["ended"], "horloge de la vérification")
        os.link(path, destination)
        self.records[stage] = record

    def evidence(self):
        require(list(self.records) == ["confirmation", "fine"], "paire froide incomplète")
        overlap = min(r["ended"] for r in self.records.values()) - max(
            r["started"] for r in self.records.values())
        require(overlap > 0, "aucun recouvrement des calculs froids")
        return dict(runs=self.records, overlap_s=overlap)


if __name__ == "__main__":
    _, core, exe, root, commands, out, seconds = sys.argv
    worker(int(core), Path(exe), Path(root), Path(commands), Path(out), float(seconds))
