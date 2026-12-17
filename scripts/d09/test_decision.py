"""Contrôles légers à comptes fictifs, sans serveur."""

import copy
from contextlib import closing
from hashlib import sha256
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest

from decision import approve, check_decision, digest, read_api, read_disk


class Fixture:
    def __init__(self):
        self.result = {"run_id": "transient-" + "a" * 32, "status": "converged", "last_accepted_time_s": 300}
        self.zip = b"contenu de test"
        self.json = json.dumps(self.result)
        self.revision = sha256(b"gazflow-result-revision/v1\0" + sha256(self.json.encode()).digest()
                               + sha256(self.zip).digest()).hexdigest()
        self.pending = {"run_id": self.result["run_id"], "revision_sha256": self.revision, "approval": None}
        self.events = []
        self.forge = False

    def request(self, route, method="GET", body=None, role="reader", expected=200, *, with_audit=False):
        if route == "/simulate/transient":
            assert method == "POST" and role == "editor"
            return self.result
        if route == "/admin/audit?before_id=16":
            assert role == "admin"
            return {"events": self.events[::-1]}
        path = "/runs/" + self.result["run_id"]
        if route == path + "/review":
            return {"review": self.pending,
                    "archive": {"kind": "transient", "result": self.result, "network_id": "pipe"}}
        assert route == path + "/approval"
        if method == "GET":
            return self.pending
        assert method == "POST" and with_audit
        if role != "validator":
            status = 403
        elif "actor" in body:
            status = 400
            if self.forge:
                self.pending = {**self.pending, "approval": {"actor": body["actor"]}}
        elif body["revision_sha256"] != self.revision:
            status = 409
        else:
            status = 200
        assert status == expected
        key = 11 + len(self.events)
        self.events.append(dict(id=key, actor="d07-" + role, role=role, method="POST",
                                route="/api/v2/runs/{run_id}/approval", http_status=status,
                                started_at_utc="2026-01-01T12:00:00.001Z", finished_at_utc="2026-01-01T12:00:00.003Z"))
        if status == 200:
            self.pending = {**self.pending, "approval": {"actor": "d07-validator", "audit_id": key,
                                                         "approved_at_utc": "2026-01-01T12:00:00.002Z"}}
        return self.pending, key

    def capture(self, path):
        with closing(sqlite3.connect(path)) as db:
            db.executescript("""
                CREATE TABLE v2_runs(id, network_id, study_kind, result_json);
                CREATE TABLE v2_study_archives(run_id, archive_zip);
                CREATE TABLE v2_run_approvals(run_id, revision_sha256, actor, approved_at_utc, audit_id);
                CREATE TABLE v2_access_audit(id, actor, role, method, route, http_status, started_at_utc, finished_at_utc);
            """)
            run = self.result["run_id"]
            db.execute("INSERT INTO v2_runs VALUES (?, 'pipe', 'transient', ?)", (run, self.json))
            db.execute("INSERT INTO v2_study_archives VALUES (?, ?)", (run, self.zip))
            db.execute("INSERT INTO v2_run_approvals VALUES (?, ?, ?, ?, ?)",
                       (run, self.revision, "d07-validator", "2026-01-01T12:00:00.002Z", 15))
            db.executemany("INSERT INTO v2_access_audit VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                           [tuple(event.values()) for event in self.events])
            db.commit()


class DecisionTest(unittest.TestCase):
    def setUp(self):
        self.api = Fixture()
        proof = approve(self.api, {"network_id": "pipe"})
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.db = Path(directory.name) / "copy.sqlite"
        self.api.capture(self.db)
        proof["snapshot"] = read_disk(self.db)
        proof["restored_offline"] = read_disk(self.db)
        proof["after_sha256"] = digest(read_api(self.api, self.api.result["run_id"], proof["http_audit_ids"]))
        self.report = {"approved_decision": proof, "loss_after_capture": {"audit": ["22"]},
                       "manifest": {"snapshot_utc": "2026-01-01T12:01:00.002Z",
                                    "evidence": {"protected": True, "approvals": 1, "archived_runs": 1,
                                                 "study_archives": 1, "last_audit_id": 21}}}
        check_decision(self.report)

    def test_denial_must_leave_review_unsigned(self):
        api = Fixture()
        api.forge = True
        with self.assertRaisesRegex(ValueError, "malgré un refus"):
            approve(api, {"network_id": "pipe"})

    def test_false_approval_even_with_consistent_observation_hashes(self):
        for field, value in (("actor", "d07-editor"), ("audit_id", 14),
                             ("approved_at_utc", "2026-01-01T12:00:05.001Z")):
            report = copy.deepcopy(self.report)
            proof = report["approved_decision"]
            proof["before"]["review"]["approval"][field] = value
            proof["after_sha256"] = digest(proof["before"])
            for part in ("snapshot", "restored_offline"):
                proof[part]["observation_sha256"] = proof["after_sha256"]
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "sans acte autorisé"):
                check_decision(report)

    def test_restore_with_altered_database_is_rejected(self):
        for query in ("UPDATE v2_run_approvals SET audit_id=14",
                      "UPDATE v2_access_audit SET role='reader' WHERE id=15",
                      "DELETE FROM v2_access_audit WHERE id=12",
                      "UPDATE v2_runs SET result_json=result_json || ' '",
                      "UPDATE v2_study_archives SET archive_zip=x'00'",
                      "DELETE FROM v2_run_approvals"):
            with self.subTest(query=query), closing(sqlite3.connect(self.db)) as db:
                db.execute(query)
                db.commit()
                with self.assertRaises(ValueError):
                    self.report["approved_decision"]["restored_offline"] = read_disk(self.db)
                    check_decision(self.report)
            self.db.unlink()
            self.api.capture(self.db)

    def test_corruption_present_in_both_copies(self):
        for part in ("snapshot", "restored_offline"):
            self.report["approved_decision"][part]["zip_sha256"] = "b" * 64
        with self.assertRaisesRegex(ValueError, "contenu restauré"):
            check_decision(self.report)

    def test_absence_or_contradiction_in_summary(self):
        for keys, value in [(("manifest", "snapshot_utc"), "2026-01-01T11:00:00.001Z"),
                            (("manifest", "evidence", "approvals"), True), (("loss_after_capture", "audit"), ["15"]),
                            (("approved_decision", "http_audit_ids"), [11, 12, 13, 14, 14]),
                            (("approved_decision", "after_sha256"), "d" * 64),
                            (("approved_decision", "before", "events", 4, "http_status"), 403)]:
            report = copy.deepcopy(self.report)
            target = report
            for key in keys[:-1]:
                target = target[key]
            target[keys[-1]] = value
            with self.subTest(keys=keys), self.assertRaises(ValueError):
                check_decision(report)
