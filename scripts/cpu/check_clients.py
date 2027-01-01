"""One durable and one HTTP study on a private server in a network-isolated container."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import tempfile
from time import monotonic, sleep

import budget

ROOT = Path(__file__).resolve().parents[2]
require = budget.require


def ticks(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(fields[11]) + int(fields[12])


def sample_threads(pid, allowed):
    for thread in Path(f"/proc/{pid}/task").iterdir():
        try:
            require(os.sched_getaffinity(int(thread.name)) <= allowed,
                    "Un fil dépasse la réservation")
        except ProcessLookupError:
            pass


def verified_budget(ids, limits, allowed, text, env):
    require(ids and allowed == set(ids), "Affinité héritée modifiée")
    host = env.get("GAZFLOW_CPU_HOST_CAPACITY")
    require(host and limits and 0 < min(limits) <= budget.allocation(float(host)),
            "Quota Docker absent ou excessif")
    if "GAZFLOW_CPU_SHARE" in env or "GAZFLOW_CPU_QUOTA" in env:
        budget.verify(ids, limits, env)
    ceiling = min(len(ids), *limits)
    workers = budget.requested_workers(max(1, int(ceiling)), env.get("GAZFLOW_MAX_THREADS"))
    slots = min(workers, 2)
    expected = {"workers": workers, "slots": slots, "rayon": workers // slots,
                "affinity_count": len(ids)}
    line, = [line for line in text.splitlines() if "Budget CPU vérifié" in line]
    plain = re.sub(r"\x1b\[[0-9;]*m", "", line)
    require('mode="quota"' in plain
            and all(re.search(rf"\b{key}={value}\b", plain) for key, value in expected.items()),
            "Groupes Rust incompatibles avec le quota")
    return ceiling


def exercise(process, log):
    deadline = monotonic() + 20
    while monotonic() < deadline:
        require(process.poll() is None, "Serveur arrêté au démarrage")
        text = log.read_text()
        match = re.search(r"API disponible sur http://localhost:(\d+)", text)
        if match:
            break
        sleep(.02)
    else:
        raise TimeoutError("Serveur indisponible")
    api = f"http://127.0.0.1:{match[1]}/api/v2"
    ids, limits = budget.observe()
    allowed = os.sched_getaffinity(process.pid)
    ceiling = verified_budget(ids, limits, allowed, text, os.environ)
    sample_threads(process.pid, allowed)
    demo = runpy.run_path(str(ROOT / "scripts/validate-demo-studies.py"))
    get = demo["get_json"]
    witness = ROOT / "docs/science/validation/demo/commandes/gaslib11-jour-commandes.json"
    document = get(api, "/networks/GasLib-11")
    study = demo["fixed_request"](demo["read_json"](witness), ROOT, "jour", document)
    study["duration_s"] = 86400
    demo["request"](api, "/jobs", body={"id": "shared", "request": study}, expected=202)
    deadline = monotonic() + 600
    while monotonic() < deadline:
        job = get(api, "/jobs/shared")
        if job["status"] == "running":
            break
        require(job["status"] == "queued", "Impossible d'observer le chevauchement")
        sleep(.01)
    else:
        raise TimeoutError("Job en attente")
    begin = monotonic()
    start = ticks(process.pid)
    # The second client arrives while the campaign owns a permit.
    observed = 0
    with ThreadPoolExecutor(max_workers=1) as client:
        http = client.submit(demo["post_json"], api, "/simulate/transient", study)
        while monotonic() < deadline:
            sample_threads(process.pid, allowed)
            job = get(api, "/jobs/shared")
            if job["status"] == "running" and http.running():
                observed += 1
            if job["status"] != "running" and http.done():
                break
            sleep(.025)
        inline = http.result(timeout=5)
    cpu = (ticks(process.pid) - start) / os.sysconf("SC_CLK_TCK")
    elapsed = monotonic() - begin
    require(job["status"] == "completed" and job["attempts"] == 1, "Job incomplet")
    require(observed, "Chevauchement des deux demandes non observé")
    require(cpu <= elapsed * ceiling + 2 / os.sysconf("SC_CLK_TCK") + (.1 if ceiling < 1 else 0),
            "Temps CPU au-dessus du plafond")
    outputs = []
    cursor = 0
    while cursor < job["block_count"]:
        page = get(api, f"/jobs/shared/blocks?after={cursor}&limit=4")
        require(page["blocks"], "Blocs absents")
        for record in page["blocks"]:
            cursor += 1
            require(record["number"] == cursor, "Bloc manquant ou répété")
            outputs.extend(record["block"]["outputs"])
    require(inline["status"] == "converged" and inline["last_accepted_time_s"] == 86400,
            "Étude HTTP incomplète")
    require(inline == {**job["result"], "run_id": inline["run_id"], "accepted_steps": outputs},
            "Résultats de file et HTTP différents")
    return {"affinity": sorted(allowed), "quota": limits, "ceiling": ceiling,
            "requested_rayon": 32, "requested_slots": 2, "server_cpu_s": cpu,
            "elapsed_s": elapsed, "accepted_steps": inline["accepted_step_count"],
            "overlap_samples": observed, "blocks": cursor,
            "samples_sha256": sha256(demo["encode"](outputs)).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    require({p.name for p in Path("/sys/class/net").iterdir()} == {"lo"},
            "Exécuter le témoin dans un conteneur --network none")
    with tempfile.TemporaryDirectory() as name:
        work = Path(name)
        (work / "dat").mkdir()
        for source in (ROOT / "back/dat").glob("GasLib-11.*"):
            (work / "dat" / source.name).symlink_to(source)
        env = dict(os.environ, GAZFLOW_DB_PATH=str(work / "audit.db"), GAZFLOW_PORT="0",
                   RUST_LOG="info", RAYON_NUM_THREADS="32", GAZFLOW_MAX_CONCURRENT_SIMULATIONS="2")
        env.pop("GAZFLOW_ACCESS_FILE", None)
        log = work / "backend.log"
        with log.open("wb") as fd:
            proc = subprocess.Popen([args.binary.resolve()], env=env, cwd=work, stdout=fd,
                                    stderr=subprocess.STDOUT)
        try:
            result = exercise(proc, log)
            result["startup"] = [s for s in log.read_text().splitlines() if "CPU" in s]
            print(json.dumps(result, indent=2, allow_nan=False))
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)


if __name__ == "__main__":
    main()
