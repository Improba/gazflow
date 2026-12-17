#!/usr/bin/env python3
"""Mesurer la continuité d'un service GazFlow privé, sans accès à une installation."""

import argparse
from contextlib import closing, contextmanager
import copy
from datetime import datetime, timedelta, timezone
from hashlib import file_digest, sha256
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
from time import monotonic, sleep

from admission import annotate
from rapprochement import authorize_retry, observe, reconcile
from decision import approve, check_decision, read_api, read_disk
from preuve import checkpoint, compare, digest, inventory, inventory_loss, require, summarize

HERE = Path(__file__).resolve().parent
D07 = HERE.parent / "d07"
sys.path.insert(0, str(D07))
from connecteurs import read_completed_run
from recette_d07 import STARTED, build_access
from temoin_d07 import build_inputs

ODRE = runpy.run_path(str(HERE.parent / "validate-odre.py"))
PROTOCOL = HERE / "criteres.json"
C = json.loads(PROTOCOL.read_bytes())


def sha(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


class Client:
    def __init__(self, port, tokens):
        self.port = port
        self.tokens = tokens
        self.address = f"http://127.0.0.1:{port}"
        self.submissions = []
        self.receipts = []

    def request(self, route, method="GET", body=None, role="reader", expected=200,
                mime="application/json", *, with_audit=False):
        headers = {"Content-Type": mime}
        if role:
            token = (self.tokens / f"{role}.token").read_text(encoding="ascii")
            headers["Authorization"] = "Bearer " + token
        if isinstance(body, dict):
            body = json.dumps(body, allow_nan=False).encode()
        with closing(HTTPConnection("127.0.0.1", self.port, timeout=15)) as http:
            http.request(method, "/api/v2" + route, body, headers)
            response = http.getresponse()
            data = response.read()
            require(response.status == expected, f"{method} {route}, HTTP {response.status}, attendu {expected}")
            if with_audit or expected in (401, 403, 409) or method != "GET":
                audit_id = int(response.getheader("X-Gazflow-Audit-Id", "0"))
                require(audit_id > 0, "audit absent")
                if with_audit:
                    return json.loads(data), audit_id
            return json.loads(data)

    def verify_access(self):
        _, self.probe_id = self.request("/identity", role=None, expected=401, with_audit=True)
        self.request("/jobs", "POST", {}, expected=403)
        require(self.request("/identity") == {
            "protected": True, "actor": "d07-reader", "role": "reader",
        }, "identité du lecteur incorrecte")

    def submit(self, key, study, version, expected=202):
        begin = monotonic()
        payload = {"id": key, "request": study, "expected_network_sha256": version}
        ticket, audit_id = self.request("/jobs", "POST", payload, "editor", expected, with_audit=True)
        if expected == 202:
            self.submissions.append({"id": key, "client_s": monotonic() - begin})
            require(ticket["id"] == key, "id modifié")
        if key in C["missing_job_ids"]:
            detail = {"input_sha256": ticket["input_sha256"]} if expected == 202 else {"field": ticket["field"]}
            self.receipts.append({"id": key, "audit_id": audit_id, "http": expected,
                                  "request_sha256": digest(payload), **detail})
        return ticket

    def wait(self, key, deadline, partial=False):
        while monotonic() < deadline:
            job = self.request(f"/jobs/{key}")
            if partial and job["block_count"] >= C["min_running_blocks"]:
                require(job["status"] == "running", "calcul déjà terminé lors de la panne")
                return job
            if job["status"] not in ("queued", "running"):
                require(not partial and job["status"] == "completed", f"{key} arrêté prématurément")
                return job
            sleep(.025 if partial else .2)
        raise TimeoutError(f"délai dépassé pour {key}")

    def blocks(self, key):
        records = []
        while True:
            page = self.request(f"/jobs/{key}/blocks?after={len(records)}&limit=8")
            records.extend(page["blocks"])
            if page["next_after"] is None:
                return records
            require(page["blocks"] and page["next_after"] == len(records), "curseur incohérent")


def environment(root, db, protected=True):
    env = dict(os.environ, GAZFLOW_DB_PATH=str(db), GAZFLOW_PORT="0", RUST_LOG="info,gazflow_admission=debug",
               GAZFLOW_MAX_CONCURRENT_SIMULATIONS="1", OMP_NUM_THREADS="1")
    env.pop("GAZFLOW_ACCESS_FILE", None)
    if protected:
        env["GAZFLOW_ACCESS_FILE"] = str(root / "access.json")
    return env


@contextmanager
def serve(binary, root, db):
    log = db.with_suffix(".log")
    spawn = monotonic()
    with log.open("xb") as handle:
        child = subprocess.Popen([binary], cwd=root, env=environment(root, db), stdout=handle,
                                 stderr=subprocess.STDOUT)
    try:
        until = monotonic() + 15
        while monotonic() < until:
            require(child.poll() is None, f"serveur arrêté, code {child.returncode}")
            if match := STARTED.search(log.read_text(encoding="utf-8")):
                client = Client(int(match[1]), root / "tokens")
                client.startup_s = monotonic() - spawn
                client.verify_access()
                yield child, client
                return
            sleep(.02)
        raise TimeoutError("démarrage hors délai")
    finally:
        if child.poll() is None:
            child.kill()
            child.wait(timeout=10)


def import_pipe(client):
    boundary = "gazflow-d09"
    parts = [("format", b"gaslib"), ("atmosphere_pa_abs", b"101325"),
             ("net", (ODRE["CORPUS"] / "conduite.net").read_bytes())]
    data = b"".join(
        f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n'.encode() + value + b"\r\n"
        for name, value in parts
    ) + f"--{boundary}--\r\n".encode()
    return client.request("/networks/import", "POST", data, "editor", 201,
                          f"multipart/form-data; boundary={boundary}")["document"]


def cases(network):
    _, profiles, _, _ = ODRE["load_corpus"]()
    case = ODRE["Case"]("rampe", 60, 1000)
    day = ODRE["study_request"](network, case, ODRE["day_profile"](profiles["rampe"], "step"),
                                ODRE["DAY"], ODRE["HOURS"])
    day["output_mode"] = "requested"
    slots = {}
    epoch = datetime(2026, 1, 1, tzinfo=timezone.utc)
    for index in range(C["queued_jobs"] + 1):
        key = f"slot-{index}" if index < C["queued_jobs"] else "slot-after-snapshot"
        study = ODRE["study_request"](network, case, [(0, -6.0)], 300, [300])
        study["output_mode"] = "requested"
        study["calendar_origin"] = {
            "start_utc": (epoch + timedelta(seconds=index * 300)).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "source": "Créneau synthétique D09",
        }
        slots[key] = study
    return day, slots


def hot_network(client, document, study):
    route = "/networks/" + document["network_id"]
    original = document["network_sha256"]
    modified = copy.deepcopy(document["network"])
    modified["nodes"][1]["elevation_m"] += 1.0
    revision = client.request(route, "PUT", {"base_sha256": original, "network": modified}, "editor")
    changed = revision["network_sha256"]
    require(changed != original, "révision sans effet")
    client.submit("stale-version", study, original, 409)
    client.request("/jobs/stale-version", expected=404)
    reverted = client.request(route, "PUT", {"base_sha256": changed, "network": document["network"]}, "editor")
    require(reverted["network_sha256"] == original, "retour arrière réseau impossible")
    return {"before": original, "during": changed, "after": reverted["network_sha256"],
            "stale_submission": 409}


def collect(client, root, replay, name, mapping, cut=False, invalid=False):
    output = root / name
    command = [sys.executable, "-B", HERE / "arreter_collecte.py" if cut else D07 / "connecteurs.py",
               "ingest", "--transport", "scada-sim", "--input", root / "inputs/telemetrie.jsonl",
               "--mapping", mapping, "--decision-ms", "160000", "--replay-bin", replay,
               "--output", output, "--access-url", client.address,
               "--token-file", client.tokens / "reader.token"]
    if cut:
        command.extend(["--disconnect-after", str(C["transport_checkpoint"])])
    proc = subprocess.run(command, cwd=root, capture_output=True, timeout=20)
    if cut:
        require(proc.returncode == 71 and not (output / "journal.json").exists()
                and not (output / "replay.json").exists(), "interruption du lecteur non observée")
        return json.loads((output / "transport-checkpoint.json").read_bytes())
    if invalid:
        journal = json.loads((output / "journal.json").read_bytes())
        require(proc.returncode == 2 and journal["state"] == "failed"
                and "unité incohérent" in journal["error"], "changement incohérent non refusé")
        return None
    require(proc.returncode == 0, "collecte incomplète")
    journal = read_completed_run(output).journal
    require(journal["authorization"]["role"] == "reader", "autorisation de collecte manquante")
    return journal


def interrupt_collector(client, root, replay):
    build_inputs(root / "inputs")
    mapping = root / "inputs/correspondance.json"
    baseline = collect(client, root, replay, "reference", mapping)
    require(baseline["decision_freshness"]["P_AMONT"]["state"] == "fresh", "point de départ périmé")
    version = sha(mapping)
    collect(client, root, replay, "cut", mapping, cut=True)
    return baseline, version


def restart_collector(client, root, replay, baseline, version):
    start = monotonic()
    mapping = root / "inputs/correspondance.json"
    source = root / "inputs/telemetrie.jsonl"
    cursor = json.loads((root / "cut/transport-checkpoint.json").read_bytes())
    checkpoint(source.read_bytes(), cursor, C["transport_checkpoint"], version, mapping.read_bytes())
    resumed = collect(client, root, replay, "resumed", mapping)
    elapsed = monotonic() - start
    require(resumed["packets"] == baseline["packets"] and
            resumed["observations_sha256"] == baseline["observations_sha256"] and
            resumed["replay_sha256"] == baseline["replay_sha256"], "divergence après reprise D07")
    ids = {packet["event_id"] for packet in resumed["packets"]}
    require(len(ids) == C["unique_events"] and len(resumed["packets"]) == C["packets"],
            "arrivées perdues ou répétées")
    candidate = json.loads(mapping.read_bytes())
    candidate["points"]["AMONT/P"]["max_age_ms"] = 59000
    update = root / "mapping-2.json"
    update.write_text(json.dumps(candidate))
    modified = collect(client, root, replay, "modified", update)
    require(modified["decision_freshness"]["P_AMONT"]["state"] == "stale", "nouveau seuil ignoré")
    candidate["points"]["AMONT/P"]["input_unit"] = "bar(g)"
    bad = root / "mapping-invalid.json"
    bad.write_text(json.dumps(candidate))
    collect(client, root, replay, "bad", bad, invalid=True)
    rollback = collect(client, root, replay, "rollback", mapping)
    require(rollback["decision_freshness"] == baseline["decision_freshness"]
            and rollback["replay_sha256"] == baseline["replay_sha256"], "retour arrière D07 refusé")
    collector = root / "collector-after-restore"
    published = subprocess.run(
        [sys.executable, "-B", D07 / "connecteurs.py", "publish", "--run", root / "reference",
         "--collector", collector, "--access-url", client.address,
         "--token-file", client.tokens / "editor.token"], cwd=root, capture_output=True, timeout=20,
    )
    require(published.returncode == 0, "attestation D07 antérieure à la sauvegarde refusée après restauration")
    release = json.loads((collector / "results.json").read_bytes())
    require(release["ingest_attestation"] == baseline["attestation"], "attestation D07 restaurée différente")
    return {"restart_s": elapsed, "next_sequence": cursor["next_sequence"],
            "packets": len(resumed["packets"]), "unique": len(ids),
            "replay_sha256": resumed["replay_sha256"], "mapping_sha256": [version, sha(update), sha(mapping)],
            "pressure": ["fresh", "stale", "fresh"], "invalid_unit_rejected": True,
            "attestation_restored": True}


def database_command(server, root, command, source, target):
    proc = subprocess.run([server, command, source, target], cwd=root,
                          capture_output=True, timeout=30, check=True)
    return json.loads(proc.stdout)


def verify_no_downgrade(server, root, db):
    # The invalid port also prevents any unprotected fallback from listening.
    env = environment(root, db, protected=False)
    env["GAZFLOW_PORT"] = "invalid"
    proc = subprocess.run([server], cwd=root, env=env, capture_output=True, timeout=10)
    require(proc.returncode != 0 and b"GAZFLOW_ACCESS_FILE" in proc.stderr,
            "redémarrage sans registre non refusé")


def peak(child):
    for line in Path(f"/proc/{child.pid}/status").read_text().splitlines():
        if line.startswith("VmHWM:"):
            return int(line.split()[1])
    raise RuntimeError("maximum RSS indisponible")


def exercise(server, replay, root, report):
    deadline = monotonic() + C["deadline_s"]
    db = root / "primary.sqlite"
    snapshot = root / "capture"
    restored = root / "reserve.sqlite"
    build_access(root)
    with serve(server, root, db) as (child, api):
        report["stage"] = "reference"
        document = import_pipe(api)
        version = document["network_sha256"]
        day, slots = cases(document["network_id"])
        require(len(ODRE["HOURS"]) == C["expected_hourly_outputs"], "protocole horaire différent")
        report["stage"] = "approval"
        decision = approve(api, slots["slot-0"])
        report["approved_decision"] = decision
        report["stage"] = "reference"
        original, mapping_sha = interrupt_collector(api, root, replay)
        started = monotonic()
        api.submit("reference", day, version)
        reference = api.wait("reference", deadline)
        require(reference["attempts"] == 1, "tentatives multiples sur la référence")
        report["reference_s"] = monotonic() - started
        report["reference"] = summarize(reference, api.blocks("reference"), C["day_s"], ODRE["HOURS"])

        report["stage"] = "charge"
        api.submit("cold", day, version)
        api.wait("cold", deadline, partial=True)
        lost = C["missing_job_ids"][0]
        accepted = {}
        for key, study in slots.items():
            if key != lost:
                ticket = api.submit(key, study, version)
                require(ticket["status"] == "queued", "consommateur non saturé")
                accepted[key] = ticket["input_sha256"]
        report["network"] = hot_network(api, document, slots[lost])
        report["stage"] = "capture"
        begin = monotonic()
        manifest = database_command(server, root, "backup", db, snapshot)
        report["backup_s"] = monotonic() - begin
        require(manifest["evidence"]["protected"], "capture non protégée")
        report["manifest"] = manifest
        ticket = api.submit(lost, slots[lost], version)
        require(ticket["status"] == "queued", "créneau postérieur déjà traité")
        accepted[lost] = ticket["input_sha256"]
        running = api.request("/jobs/cold")
        require(running["status"] == "running", "interruption trop tardive")
        report["before_crash"] = {"observed_blocks": running["block_count"],
                                  "peak_rss_kib": peak(child)}
        primary = api
        crash = monotonic()
        child.kill()
        child.wait(timeout=10)

    report["stage"] = "restore"
    begin = monotonic()
    require(manifest == database_command(server, root, "restore", snapshot, restored),
            "manifeste différent après restauration")
    report["restore_s"] = monotonic() - begin
    captured = inventory(snapshot / "studies.sqlite")
    copy_rows = inventory(restored)
    source = inventory(db)
    losses = inventory_loss(captured, copy_rows, source)
    require(losses["jobs"] == C["missing_job_ids"] and losses["audit"],
            "perte simulée non mesurée")
    report["loss_after_capture"] = losses
    report["inventory"] = {
        label: {table: len(rows) for table, rows in evidence.items()}
        for label, evidence in [("snapshot", captured), ("live_at_crash", source),
                                ("restored_offline", copy_rows)]
    }
    require(len(captured["jobs"]) == C["queued_jobs"] + 2, "file incomplète à la capture")
    report["snapshot_inventory_sha256"] = digest(captured)
    report["restored_inventory_sha256"] = digest(copy_rows)
    decision["snapshot"] = read_disk(snapshot / "studies.sqlite")
    decision["restored_offline"] = read_disk(restored)
    verify_no_downgrade(server, root, restored)

    report["stage"] = "restart"
    with serve(server, root, restored) as (child, api):
        prefix = api.request("/jobs/cold")
        report["read_recovery_s"] = monotonic() - crash
        require(prefix["status"] == "running" and prefix["attempts"] == 1,
                "préfixe non observé avant expiration du bail")
        records = api.blocks("cold")
        require(len(records) == prefix["block_count"] >= C["min_running_blocks"]
                and prefix["result"] is None, "préfixe incorrect ou présenté comme final")
        report["coverage_at_restart"] = {
            "last_durable_time_s": records[-1]["block"]["times_s"][-1],
            "requested_end_s": C["day_s"], "blocks": len(records),
            "job_status": prefix["status"], "complete": False,
        }
        require(report["coverage_at_restart"]["last_durable_time_s"] < C["day_s"],
                "aucune fenêtre hydraulique manquante")
        api.request("/jobs/" + lost, expected=404)
        report["gap_at_restart"] = {
            "id": lost, "start_utc": slots[lost]["calendar_origin"]["start_utc"],
            "duration_s": slots[lost]["duration_s"], "lookup_http": 404,
            "accepted_input_sha256": accepted[lost],
        }
        report["protection"] = {"no_registry_rejected": True, "anonymous": 401, "reader_write": 403}
        report["stage"] = "replay"
        report["connector"] = restart_collector(api, root, replay, original, mapping_sha)
        watermark = manifest["evidence"]["last_audit_id"]
        original_job = observe(db, lost, primary.receipts, watermark)
        authorize_retry(original_job, report, digest({"id": lost, "request": slots[lost],
                                                      "expected_network_sha256": version}))
        replayed = api.submit(lost, slots[lost], version)
        require(replayed["input_sha256"] == accepted[lost], "entrées de rattrapage différentes")
        duplicate = api.submit(lost, slots[lost], version)
        require(duplicate["input_sha256"] == accepted[lost], "soumission répétée divergente")
        report["slots"] = {}
        for key, study in slots.items():
            job = api.wait(key, deadline)
            require(job["attempts"] == 1 and job["input_sha256"] == accepted[key],
                    "créneau perdu ou exécuté plusieurs fois")
            require(job["result"]["calendar_origin"] == study["calendar_origin"], "créneau déplacé")
            summary = summarize(job, api.blocks(key), 300, [300])
            report["slots"][key] = {
                "start_utc": study["calendar_origin"]["start_utc"],
                "queued_s": job["started_at"] - job["queued_at"],
                "input_sha256": summary["input_sha256"], "reissued": key == lost,
            }

        report["stage"] = "complete"
        job = api.wait("cold", deadline)
        report["day_recovery_s"] = monotonic() - crash
        require(job["attempts"] == C["expected_day_attempts"], "nombre de tentatives inattendu")
        blocks = api.blocks("cold")
        require(blocks[:len(records)] == records, "préfixe durable remplacé")
        report["resumed"] = summarize(job, blocks, C["day_s"], ODRE["HOURS"])
        compare(report["reference"], report["resumed"])
        report["attempts"] = job["attempts"]
        report["peak_rss_restored_kib"] = peak(child)
        durations = primary.submissions + api.submissions
        report["max_submit_s"] = max(row["client_s"] for row in durations)
        report["accepted_submissions"] = len(durations)
        report["stage"] = "conflict"
        path = "/jobs/" + lost
        before = digest(api.request(path))
        api.submit(lost, slots["slot-0"], version, 409)
        after = digest(api.request(path))
        report["stage"] = "review"
        run_id = decision["before"]["review"]["run_id"]
        decision["after_sha256"] = digest(read_api(api, run_id, decision["http_audit_ids"]))
        check_decision(report)
        report["stage"] = "complete"

    report["admission_observations"] = {
        label: annotate(path.with_suffix(".log").read_text(encoding="utf-8"),
                        report["server_sha256"], client.submissions, client.startup_s)
        for label, path, client in [("primary", db, primary), ("restored", restored, api)]
    }
    require(len(primary.submissions) == C["queued_jobs"] + 3 and len(api.submissions) == 2,
            "soumissions manquantes")

    report["budgets_met"] = {
        "read": report["read_recovery_s"] <= C["max_recovery_to_authorized_read_s"],
        "day": report["day_recovery_s"] <= C["max_recovery_to_complete_day_s"],
        "ingest": report["connector"]["restart_s"] <= C["max_replay_connector_s"],
        "admission": report["max_submit_s"] <= C["max_single_submit_s"],
    }
    require(all(report["budgets_met"].values()), "dépassement du budget de laboratoire")
    report["stage"] = "reconciliation"
    report["job_reconciliation"] = {
        "primary": original_job,
        "restored": observe(restored, lost, api.receipts, watermark, api.probe_id),
        "before_conflict_sha256": before, "after_conflict_sha256": after,
    }
    require(reconcile(report), "rapprochement non confirmé")
    report["stage"] = "complete"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("replay", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    server = args.server.resolve(strict=True)
    replay = args.replay.resolve(strict=True)
    report = {"schema": "gazflow-continuity/v2", "stage": "startup", "passed": False,
              "criteria": C, "criteria_sha256": sha(PROTOCOL), "server_sha256": sha(server),
              "connector_replay_sha256": sha(replay), "cpu_affinity": sorted(os.sched_getaffinity(0))}
    with args.report.open("x", encoding="utf-8") as output:
        try:
            with tempfile.TemporaryDirectory(prefix="gazflow-d09-") as name:
                exercise(server, replay, Path(name), report)
            report["passed"] = True
        except Exception as error:
            report["failure"] = str(error)
            raise
        finally:
            json.dump(report, output, ensure_ascii=False, indent=2, allow_nan=False)
            output.write("\n")


if __name__ == "__main__":
    main()
