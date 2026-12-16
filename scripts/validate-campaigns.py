#!/usr/bin/env python3
"""Exercise two offline campaigns and cold reconstruction on an isolated local server."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import time
from urllib.error import URLError
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
DEMO = runpy.run_path(str(ROOT / "scripts/validate-demo-studies.py"))
ODRE = runpy.run_path(str(ROOT / "scripts/validate-odre.py"))
API = "http://127.0.0.1:3018/api/v2"
get = DEMO["get_json"]
post = DEMO["post_json"]
require = DEMO["require"]


def start(binary, db, cwd):
    proc = subprocess.Popen([binary], cwd=cwd, env={
        **os.environ, "GAZFLOW_DB_PATH": str(db), "GAZFLOW_PORT": "3018",
        "GAZFLOW_MAX_CONCURRENT_SIMULATIONS": "1", "OMP_NUM_THREADS": "1",
    })
    for _ in range(120):
        require(proc.poll() is None, "Serveur arrêté au démarrage")
        try:
            with urlopen("http://127.0.0.1:3018/api/health", timeout=1) as response:
                if response.read() == b"ok":
                    return proc
        except URLError:
            time.sleep(.1)
    proc.terminate()
    proc.wait()
    raise RuntimeError("Démarrage trop long")


def peak(proc):
    for line in Path(f"/proc/{proc.pid}/status").read_text().splitlines():
        if line.startswith("VmHWM:"):
            return int(line.split()[1])
    raise RuntimeError("Mesure du maximum RSS indisponible")


def requests():
    doc = get(API, "/networks/GasLib-11")
    controls = ROOT / "docs/science/validation/demo/commandes"
    for label in ["jour", "pointe"]:
        witness = DEMO["read_json"](controls / f"gaslib11-{label}-commandes.json")
        yield label, DEMO["fixed_request"](witness, ROOT, label, doc)
    _, profiles, _, _ = ODRE["load_corpus"]()
    case = ODRE["Case"]("rampe", 60, 1000)
    points = ODRE["day_profile"](profiles[case.profile], case.interpolation)
    request = ODRE["study_request"](ODRE["upload_pipe"](API), case, points, ODRE["DAY"], ODRE["HOURS"])
    request["output_mode"] = "requested"
    yield "odre", request


def client(action, key, *args):
    command = [sys.executable, "-B", ROOT / "scripts/gazflow-campaign.py", "--api", API, action, key, *args]
    return subprocess.check_output(command, timeout=600, text=True).splitlines()


def submit(key, request):
    ticket = DEMO["request"](API, "/jobs", body={"id": key, "request": request}, expected=202)[1]
    require(ticket["id"] == key, "Identifiant modifié")
    return ticket


def wait(key, prefix=False):
    deadline = time.monotonic() + 600
    while time.monotonic() < deadline:
        job = get(API, f"/jobs/{key}")
        if prefix and job["block_count"] >= 2:
            require(job["status"] == "running", "Processus trop rapide, interruption non éprouvée")
            return job
        if job["status"] not in ("queued", "running"):
            require(job["status"] == "completed", job)
            return job
        time.sleep(.04 if prefix else .2)
    raise RuntimeError(f"Calcul inachevé {key}")


def check(job, expected):
    key = job["id"]
    cursor, times, outputs, digest = 0, [], [], hashlib.sha256()
    while True:
        page = get(API, f"/jobs/{key}/blocks?after={cursor}&limit=4")
        for record in page["blocks"]:
            cursor += 1
            require(record["number"] == cursor, "Page incomplète")
            block = record["block"]
            times.extend(block["times_s"])
            outputs.extend(block["outputs"])
            digest.update(bytes.fromhex(block["checkpoint_sha256"]))
        if page["next_after"] is None:
            break
        require(page["next_after"] == cursor and page["blocks"], "Curseur incohérent")
    require(cursor == job["block_count"], "Blocs manquants")
    require(times == sorted(set(times)) and len(times) == expected["accepted_step_count"], "Pas manquant ou répété")
    require(times[-1] == expected["last_accepted_time_s"], "Horizon différent")
    actual = {**job["result"], "run_id": expected["run_id"], "accepted_steps": outputs}
    require(actual == expected and actual["status"] == "converged", f"{key} diffère du calcul indépendant de la file")
    return {
        "attempts": job["attempts"], "blocks": cursor, "accepted_steps": len(times),
        "outputs": len(outputs), "last_time_s": times[-1], "checkpoints_sha256": digest.hexdigest(),
        "queued_s": job["started_at"] - job["queued_at"],
        "elapsed_since_first_claim_s": job["finished_at"] - job["started_at"],
    }


def exercise(binary, out):
    with tempfile.TemporaryDirectory() as name:
        work = Path(name)
        db = work / "campaign.sqlite"
        proc = start(binary, db, ROOT / "back")
        report = {"schema": "gazflow-campaign-check/v1", "profile_path": binary.parent.name, "jobs": {}}
        try:
            cases = dict(requests())
            reference = {}
            for key, request in cases.items():
                begin = time.monotonic()
                reference[key] = post(API, "/simulate/transient", request)
                report["jobs"][key] = {"batch_s": time.monotonic() - begin}
            for key, request in cases.items():
                file = work / f"{key}.json"
                file.write_text(json.dumps(request))
                ticket = json.loads(client("submit", key, file)[0])
                require(ticket["id"] == key, "Identifiant incorrect")
            for key in cases:
                lines = client("collect", key)
                job = wait(key)
                require(len(lines) == job["block_count"] + 1 and json.loads(lines[-1])["job"] == job,
                        "Sortie de campagne incomplète")
                require(job["attempts"] == 1, "Exécution répétée")
                report["jobs"][key].update(check(job, reference[key]))
                print(key, report["jobs"][key], flush=True)
            submit("cold", cases["odre"])
            submit("cancel-test", cases["pointe"])
            cancelled = json.loads(client("cancel", "cancel-test")[0])
            require(cancelled["status"] == "cancelled" and cancelled == json.loads(client("cancel", "cancel-test")[0]),
                    "Annulation répétée incohérente")
            before = wait("cold", prefix=True)
            report["prefix_blocks_observed"] = before["block_count"]
            report["source_peak_rss_kib"] = peak(proc)
            # Terminate only this test's private child. Keep the actual SQLite lease.
            proc.kill()
            proc.wait()
            start_cold = time.monotonic()
            proc = start(binary, db, work)
            restored = wait("cold")
            require(restored["attempts"] == 2, "Reprise absente")
            report["jobs"]["cold"] = check(restored, reference["odre"])
            require(report["jobs"]["cold"]["checkpoints_sha256"] == report["jobs"]["odre"]["checkpoints_sha256"],
                    "Trajectoires différentes entre reprise et exécution continue")
            report["restart_including_lease_s"] = time.monotonic() - start_cold
            report["restart_peak_rss_kib"] = peak(proc)
            report["database_bytes"] = db.stat().st_size
            report["input_sha256"] = restored["input_sha256"]
            out.write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")
            print("Reprise vérifiée", report["jobs"]["cold"], flush=True)
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    exercise(args.binary.resolve(), args.report.resolve())
