"""Témoin D09 d’une décision synthétique, sans droit ni compte permanent."""

from contextlib import closing
from datetime import datetime
from hashlib import sha256
import json
from pathlib import Path
import re
import sqlite3

if __package__:
    from .preuve import digest, require
else:
    from preuve import digest, require

ROUTE = "/api/v2/runs/{run_id}/approval"
ATTEMPTS = (("reader", 403), ("editor", 403), ("validator", 400),
            ("validator", 409), ("validator", 200))
SHA = re.compile("[0-9a-f]{64}")


def observation(review, events, network_id, result):
    require(result["run_id"] == review["run_id"] and result["status"] == "converged"
            and result["last_accepted_time_s"] == 300, "étude synthétique différente ou incomplète")
    return {"review": review, "events": events, "network_id": network_id, "result_sha256": digest(result)}


def read_api(api, run_id, ids):
    page = api.request(f"/admin/audit?before_id={ids[-1] + 1}", role="admin")
    events = [event for event in reversed(page["events"]) if event["id"] in ids]
    viewed = api.request(f"/runs/{run_id}/review")
    archive = viewed["archive"]
    require(archive["kind"] == "transient", "nature de l’étude différente")
    return observation(viewed["review"], events, archive["network_id"], archive["result"])


def approve(api, study):
    result = api.request("/simulate/transient", "POST", study, "editor")
    run_id = result["run_id"]
    path = f"/runs/{run_id}/approval"
    initial = api.request(path)
    require(initial["run_id"] == run_id and initial["approval"] is None, "décision préexistante")
    revision = initial["revision_sha256"]
    ids = []
    for role, status in ATTEMPTS:
        body = {"revision_sha256": revision}
        if status == 400:
            body["actor"] = "d07-admin"  # Tentative de choisir l’auteur de la décision.
        if status == 409:
            body["revision_sha256"] = ("0" if revision[0] != "0" else "1") + revision[1:]
        answer, audit_id = api.request(path, "POST", body, role, status, with_audit=True)
        ids.append(audit_id)
        if status != 200:
            require(api.request(path) == initial, "décision créée malgré un refus")
    before = read_api(api, run_id, ids)
    require(before["review"] == answer and answer["revision_sha256"] == revision
            and before["network_id"] == study["network_id"] and before["result_sha256"] == digest(result),
            "réponse, étude et approbation incohérentes")
    check_audit(before, ids)
    return {"http_audit_ids": ids, "before": before}


def read_disk(path):
    # La base privée hors ligne ne doit contenir qu’une seule décision.
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        db.row_factory = sqlite3.Row
        rows = db.execute("""
            SELECT p.*, r.network_id, r.result_json, z.archive_zip FROM v2_run_approvals p
            JOIN v2_runs r ON r.id=p.run_id AND r.study_kind='transient'
            JOIN v2_study_archives z ON z.run_id=p.run_id
        """).fetchall()
        require(len(rows) == 1, "décision ou archive absente ou ambiguë")
        row = rows[0]
        events = [dict(event) for event in db.execute(
            "SELECT * FROM v2_access_audit WHERE route=? AND method='POST' ORDER BY id", (ROUTE,))]
    review = {"run_id": row["run_id"], "revision_sha256": row["revision_sha256"],
              "approval": {key: row[key] for key in ("actor", "approved_at_utc", "audit_id")}}
    data = observation(review, events, row["network_id"], json.loads(row["result_json"]))
    return {"observation_sha256": digest(data), "json_sha256": sha256(row["result_json"].encode()).hexdigest(),
            "zip_sha256": sha256(row["archive_zip"]).hexdigest()}


def instant(value):
    require(isinstance(value, str) and value.endswith("Z"), "horodatage UTC absent de la décision")
    return datetime.fromisoformat(value)


def check_audit(before, ids):
    review, events = before["review"], before["events"]
    decision = review["approval"]
    require(re.fullmatch("transient-[0-9a-f]{32}", review["run_id"]) and SHA.fullmatch(before["result_sha256"])
            and SHA.fullmatch(review["revision_sha256"]) and before["network_id"], "identité de l’étude absente")
    require(isinstance(events, list) and isinstance(ids, list) and all(type(key) is int and key > 0 for key in ids)
            and sorted(set(ids)) == ids and len(ids) == len(events) == len(ATTEMPTS),
            "tentatives de validation incomplètes")
    for event, key, (role, status) in zip(events, ids, ATTEMPTS):
        require(type(event["id"]) is int and event["id"] == key and event["actor"] == f"d07-{role}"
                and event["role"] == role and event["route"] == ROUTE and event["method"] == "POST"
                and event["http_status"] == status and instant(event["started_at_utc"]) <= instant(event["finished_at_utc"]),
                "audit d’approbation absent ou incohérent")
    success = events[-1]
    require(decision["actor"] == success["actor"] and type(decision["audit_id"]) is int
            and decision["audit_id"] == success["id"] and instant(success["started_at_utc"])
            <= instant(decision["approved_at_utc"]) <= instant(success["finished_at_utc"]),
            "approbation sans acte autorisé correspondant")


def check_decision(report):
    evidence = report["manifest"]["evidence"]
    require(evidence["protected"] is True and all(type(evidence[key]) is int and evidence[key] == 1
            for key in ("approvals", "archived_runs", "study_archives")), "compte de décisions ou d’archives incohérent")
    require("approved_decision" in report, "preuve de décision synthétique absente")
    proof = report["approved_decision"]
    before, ids = proof["before"], proof["http_audit_ids"]
    check_audit(before, ids)
    require(ids[-1] <= evidence["last_audit_id"]
            and instant(before["events"][-1]["finished_at_utc"]) <= instant(report["manifest"]["snapshot_utc"])
            and not set(ids).intersection(map(int, report["loss_after_capture"]["audit"])),
            "décision absente de l’audit de la capture")
    stored = proof["snapshot"]
    require(stored == proof["restored_offline"] and stored["observation_sha256"] == proof["after_sha256"]
            == digest(before), "décision, résultat ou audit modifié à la reprise")
    require(SHA.fullmatch(stored["json_sha256"]) and SHA.fullmatch(stored["zip_sha256"]),
            "empreintes du résultat et du ZIP attendues")
    revision = sha256(b"gazflow-result-revision/v1\0" + bytes.fromhex(stored["json_sha256"])
                      + bytes.fromhex(stored["zip_sha256"])).hexdigest()
    require(revision == before["review"]["revision_sha256"], "approbation étrangère au contenu restauré")


if __name__ == "__main__":
    import sys

    def unique_fields(pairs):
        require(len(dict(pairs)) == len(pairs), "champ répété dans le rapport")
        return dict(pairs)

    report = json.loads(Path(sys.argv[1]).read_bytes(), object_pairs_hook=unique_fields)
    require(report["schema"] == "gazflow-continuity/v2" and report["passed"] is True
            and report["stage"] == "complete", "recette D09 incomplète")
    check_decision(report)
    print("D09, décision synthétique et audit conservés")
