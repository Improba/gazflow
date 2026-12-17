"""Contrôle du créneau postérieur à la capture sur le seul banc D09."""

from contextlib import closing
from hashlib import sha256
import json
from pathlib import Path
import sqlite3
import sys

from decision import SHA, check_decision, instant, read_disk
from preuve import digest, require


def observe(path, key, receipts, watermark, probe_id=None):
    """Lire les deux bases privées arrêtées. Ne jamais recréer une entrée d’audit."""
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        db.row_factory = sqlite3.Row
        rows = db.execute("SELECT id, digest, input, status, attempts FROM v2_jobs WHERE id=?", (key,)).fetchall()
        require(len(rows) == 1, "tâche absente ou ambiguë")
        row = rows[0]
        require(sha256(row["input"].encode()).hexdigest() == row["digest"], "entrée SQLite altérée")
        frozen = json.loads(row["input"])
        # Base dédiée, un seul éditeur et aucune autre soumission après la capture.
        events = [dict(e) for e in db.execute(
            "SELECT * FROM v2_access_audit WHERE id>? AND method='POST' AND route='/api/v2/jobs' "
            "AND role='editor' ORDER BY id", (watermark,))]
        restart = {}
        if probe_id is not None:
            event = db.execute("SELECT * FROM v2_access_audit WHERE id=?", (probe_id,)).fetchone()
            require(event is not None, "sonde de redémarrage absente")
            restart = {"probe_id": probe_id, "probe": dict(event)}
        require(db.execute("SELECT count(*) FROM v2_run_approvals").fetchone()[0] == 1,
                "décision manquante ou supplémentaire")
    return {**restart, "receipts": receipts, "events": events, "job": {
                "id": row["id"], "input_sha256": row["digest"], "attempts": row["attempts"],
                "status": row["status"], "server_sha256": frozen["binary_sha256"],
                "start_utc": frozen["calendar_origin"]["start_utc"]},
            "decision_sha256": digest(read_disk(path))}


def check_branch(branch, gap, watermark, statuses, report):
    receipts, events = branch["receipts"], branch["events"]
    require(len(receipts) == len(events) == len(statuses), "nombre de reçus ou d’audits différent")
    prior = watermark
    for receipt, event, status in zip(receipts, events, statuses, strict=True):
        require(type(event["id"]) is int and type(receipt["audit_id"]) is int
                and prior < event["id"] == receipt["audit_id"] and event["method"] == "POST"
                and event["route"] == "/api/v2/jobs" and event["actor"] == "d07-editor"
                and event["role"] == "editor" and event["http_status"] == receipt["http"] == status
                and instant(report["manifest"]["snapshot_utc"]) <= instant(event["started_at_utc"])
                <= instant(event["finished_at_utc"]), "écriture d’audit incompatible avec le reçu")
        prior = event["id"]
        require(receipt["id"] == gap["id"] and SHA.fullmatch(receipt["request_sha256"]),
                "demande de soumission différente")
        if status == 202:
            require(receipt["input_sha256"] == gap["accepted_input_sha256"], "entrée réémise différente")
        else:
            require(receipt["field"] == "id" and "input_sha256" not in receipt, "conflit de clé non démontré")
    job = branch["job"]
    require(job["id"] == gap["id"] and job["input_sha256"] == gap["accepted_input_sha256"]
            and job["start_utc"] == gap["start_utc"] and job["server_sha256"] == report["server_sha256"]
            and type(job["attempts"]) is int, "tâche SQLite différente du ticket")
    require(branch["decision_sha256"] == digest(report["approved_decision"]["snapshot"]),
            "décision ou journal d’approbation modifié après capture")


def authorize_retry(source, report, request_sha256):
    """Refus avant toute nouvelle émission si la source ne démontre pas une attente."""
    gap = report["gap_at_restart"]
    decision = report["approved_decision"]
    require(decision["snapshot"] == decision["restored_offline"] and
            decision["snapshot"]["observation_sha256"] == digest(decision["before"]),
            "décision ou audit modifié avant réémission")
    require(gap["lookup_http"] == 404 and report["loss_after_capture"]["jobs"] == [gap["id"]],
            "absence après restauration non établie")
    check_branch(source, gap, report["manifest"]["evidence"]["last_audit_id"], (202,), report)
    original, = source["receipts"]
    require([str(original["audit_id"])] == report["loss_after_capture"]["audit"],
            "audit source sans rapport avec la perte")
    require(original["request_sha256"] == request_sha256 and source["job"]["status"] == "queued"
            and source["job"]["attempts"] == 0, "demande modifiée ou déjà lancée")


def reconcile(report):
    """Une perte de même cardinalité ne démontre pas à elle seule une correspondance."""
    check_decision(report)
    gap, losses = report["gap_at_restart"], report["loss_after_capture"]
    key = gap["id"]
    inventory = report["inventory"]
    snapshot, live = inventory["snapshot"], inventory["live_at_crash"]
    evidence = report["manifest"]["evidence"]
    watermark = evidence["last_audit_id"]
    slot = report["slots"][key]
    require(losses["jobs"] == [key] == report["criteria"]["missing_job_ids"]
            and gap["lookup_http"] == 404 and gap["duration_s"] == 300 and slot["reissued"] is True
            and slot["input_sha256"] == gap["accepted_input_sha256"] and SHA.fullmatch(slot["input_sha256"])
            and slot["start_utc"] == gap["start_utc"], "créneau réémis incompatible")
    require(SHA.fullmatch(report["server_sha256"]) and SHA.fullmatch(report["snapshot_inventory_sha256"])
            and report["snapshot_inventory_sha256"] == report["restored_inventory_sha256"]
            and snapshot == inventory["restored_offline"] and snapshot["jobs"] == evidence["jobs"]
            and snapshot["audit"] == evidence["audit_events"] and live["jobs"] == snapshot["jobs"] + 1
            and live["audit"] == snapshot["audit"] + 1 and len(losses["audit"]) == 1
            and type(watermark) is int and int(losses["audit"][0]) > watermark,
            "pertes après capture incohérentes")
    admissions = report["admission_observations"]
    before, after = ([x["id"] for x in admissions[label]["submissions"]] for label in ("primary", "restored"))
    require(len(before) == len(set(before)) == snapshot["jobs"] + 1 and before[-1] == key and after == [key, key]
            and report["accepted_submissions"] == len(before) + len(after), "soumissions incohérentes")
    if "job_reconciliation" not in report:
        return None
    proof = report["job_reconciliation"]
    source, target = proof["primary"], proof["restored"]
    check_branch(target, gap, watermark, (202, 202, 409), report)
    replay, duplicate, conflict = target["receipts"]
    authorize_retry(source, report, replay["request_sha256"])
    original, = source["receipts"]
    require(replay["request_sha256"] == duplicate["request_sha256"] != conflict["request_sha256"], "contenu des demandes incompatible avec le conflit")
    require(target["job"]["status"] == "completed" and target["job"]["attempts"] == 1,
            "tentatives multiples ou tâche non récupérée")
    require(SHA.fullmatch(proof["before_conflict_sha256"])
            and proof["before_conflict_sha256"] == proof["after_conflict_sha256"], "tâche remplacée au conflit")
    probe = target["probe"]
    require(type(target["probe_id"]) is int and target["probe_id"] == probe["id"]
            and watermark < probe["id"] < replay["audit_id"] and probe["actor"] is None
            and probe["role"] is None and probe["http_status"] == 401 and probe["method"] == "GET"
            and probe["route"] == "/api/v2/identity" and instant(report["manifest"]["snapshot_utc"])
            <= instant(probe["started_at_utc"]) <= instant(probe["finished_at_utc"]),
            "sonde de redémarrage incohérente")
    return {"primary_job_audit": original["audit_id"], "restored_anonymous_probe": probe["id"],
            "restored_job_audits": [item["audit_id"] for item in target["receipts"]]}


def load(path):
    def unique(pairs):
        require(len(dict(pairs)) == len(pairs), "clé dupliquée")
        return dict(pairs)

    report = json.loads(path.read_bytes(), object_pairs_hook=unique)
    require(report["schema"] == "gazflow-continuity/v2" and report["passed"] is True
            and report["stage"] == "complete" and not report.get("failure"), "preuve D09 incomplète")
    return report


if __name__ == "__main__":
    try:
        report = load(Path(sys.argv[1]))
        outcome = reconcile(report)
        print(json.dumps({"job": report["gap_at_restart"]["id"], "lost_audit_ids": report["loss_after_capture"]["audit"],
                          "association": outcome, "status": "verified" if outcome else "unproven"}))
        sys.exit(0 if outcome else 1)
    except (OSError, KeyError, TypeError, IndexError, ValueError) as err:
        print(f"Preuve D09 invalide ({err})", file=sys.stderr)
        sys.exit(2)
