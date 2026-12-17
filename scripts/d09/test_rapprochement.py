"""Contre-exemples D09. Les preuves lues en argument restent inchangées."""

from contextlib import closing
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sqlite3
import sys
import tempfile
import unittest

from decision import approve, read_disk
from preuve import digest
from rapprochement import authorize_retry, load, observe, reconcile
from test_decision import Fixture

KEY = "synthetic-only"
START = "2026-01-01T00:40:00Z"


class Reconciliation(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        api = Fixture()
        decision = approve(api, {"network_id": "pipe"})
        frozen = json.dumps({"calendar_origin": {"start_utc": START}, "binary_sha256": "1"*64})
        fingerprint = sha256(frozen.encode()).hexdigest()

        def database(label, attempts, events):
            path = Path(directory.name) / label
            api.capture(path)
            receipts = []
            with closing(sqlite3.connect(path)) as db:
                db.execute("CREATE TABLE v2_jobs(id,digest,input,status,attempts)")
                db.execute("INSERT INTO v2_jobs VALUES (?,?,?,?,?)",
                           (KEY, fingerprint, frozen, "completed" if attempts else "queued", attempts))
                for key, code in events:
                    actor = ("d07-editor", "editor", "POST", "/api/v2/jobs") if code != 401 else (
                        None, None, "GET", "/api/v2/identity")
                    db.execute("INSERT INTO v2_access_audit VALUES (?,?,?,?,?,?,?,?)", (
                        key, *actor, code, "2026-01-01T12:02:00.001Z", "2026-01-01T12:02:00.002Z"))
                    if code != 401:
                        receipts.append({"id": KEY, "audit_id": key, "http": code,
                                         "request_sha256": ("2" if code == 202 else "3") * 64,
                                         **({"input_sha256": fingerprint} if code == 202 else {"field": "id"})})
                db.commit()
            return path, receipts

        primary, first = database("primary", 0, [(21, 202)])
        target, after = database("restored", 1, [(21, 401), (32, 202), (33, 202), (34, 409)])
        decision.update(snapshot=read_disk(primary), restored_offline=read_disk(target),
                        after_sha256=digest(decision["before"]))
        self.report = {
            "approved_decision": decision, "criteria": {"missing_job_ids": [KEY]}, "server_sha256": "1"*64,
            "manifest": {"snapshot_utc": "2026-01-01T12:01:00Z",
                         "evidence": {"protected": True, "approvals": 1, "archived_runs": 1,
                                      "study_archives": 1, "last_audit_id": 20, "audit_events": 20, "jobs": 10}},
            "inventory": {"snapshot": {"jobs": 10, "audit": 20}, "restored_offline": {"jobs": 10, "audit": 20},
                          "live_at_crash": {"jobs": 11, "audit": 21}},
            "loss_after_capture": {"jobs": [KEY], "audit": ["21"]},
            "gap_at_restart": {"id": KEY, "start_utc": START, "accepted_input_sha256": fingerprint,
                               "lookup_http": 404, "duration_s": 300},
            "slots": {KEY: {"input_sha256": fingerprint, "start_utc": START, "reissued": True}},
            "snapshot_inventory_sha256": "a"*64, "restored_inventory_sha256": "a"*64,
            "accepted_submissions": 13,
            "admission_observations": {"primary": {"submissions": [{"id": str(i)} for i in range(10)] + [{"id": KEY}]},
                                       "restored": {"submissions": [{"id": KEY}, {"id": KEY}]}},
            "job_reconciliation": {"primary": observe(primary, KEY, first, 20),
                                   "restored": observe(target, KEY, after, 20, 21),
                                   "before_conflict_sha256": "4"*64, "after_conflict_sha256": "4"*64},
        }

    def test_same_id_belongs_to_different_databases(self):
        self.assertEqual(reconcile(self.report), {"primary_job_audit": 21, "restored_anonymous_probe": 21,
                                                   "restored_job_audits": [32, 33, 34]})
        del self.report["job_reconciliation"]
        self.assertIsNone(reconcile(self.report))

    def test_no_retry_if_uncertain(self):
        primary = self.report["job_reconciliation"]["primary"]
        with self.assertRaises(ValueError):
            authorize_retry(primary, self.report, "5"*64)
        changed = deepcopy(self.report)
        changed["approved_decision"]["restored_offline"]["observation_sha256"] = "b"*64
        with self.assertRaises(ValueError):
            authorize_retry(primary, changed, "2"*64)
        primary["job"]["attempts"] = 1
        with self.assertRaises(ValueError):
            authorize_retry(primary, self.report, "2"*64)

    def test_mismatched_ticket_retries_conflict_and_approval(self):
        for keys, value in [(("primary", "events", 0, "route"), "/api/v2/runs/{run_id}/approval"),
                            (("primary", "receipts", 0, "audit_id"), 22),
                            (("restored", "receipts", 1, "audit_id"), 32),
                            (("restored", "receipts", 1, "input_sha256"), "6"*64),
                            (("restored", "receipts", 2, "request_sha256"), "2"*64),
                            (("restored", "receipts", 2, "field"), "expected_network_sha256"),
                            (("restored", "events", 2, "http_status"), 202),
                            (("restored", "probe", "method"), "POST"),
                            (("restored", "job", "attempts"), 2),
                            (("restored", "decision_sha256"), "0"*64),
                            (("after_conflict_sha256",), "5"*64)]:
            report = deepcopy(self.report)
            target = report["job_reconciliation"]
            for key in keys[:-1]:
                target = target[key]
            target[keys[-1]] = value
            with self.subTest(keys=keys), self.assertRaises(ValueError):
                reconcile(report)


def counterexamples(path):
    report = load(path)
    reconcile(report)
    for mutate in (
        lambda r: r["loss_after_capture"].update(audit=[str(r["manifest"]["evidence"]["last_audit_id"])]),
        lambda r: r["loss_after_capture"].update(audit=[]),
        lambda r: r["admission_observations"]["restored"]["submissions"].pop(),
        lambda r: r["gap_at_restart"].update(lookup_http=200),
        lambda r: r["gap_at_restart"].update(accepted_input_sha256=""),
        lambda r: r["manifest"]["evidence"].update(approvals=2),
        lambda r: r.update(job_reconciliation={"primary": {"audit_id": r["loss_after_capture"]["audit"][0]}}),
    ):
        changed = deepcopy(report)
        mutate(changed)
        try:
            reconcile(changed)
        except (KeyError, ValueError):
            continue
        raise AssertionError("contradiction acceptée")
    print("Sept contradictions refusées sur copies en mémoire")


if __name__ == "__main__":
    if len(sys.argv) == 2 and not sys.argv[1].startswith("-"):
        counterexamples(Path(sys.argv[1]))
    else:
        unittest.main()
