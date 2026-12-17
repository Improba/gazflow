"""Contre-essais de la consolidation D10."""

import copy
from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest

from recette import (Catalog, D07_TESTS, HERE, d05, d07_protected, d08_browser, d09_current,
                     d01_public, d06_browser, current_evidence, historical, read_json, recent, statistical)


class MemoryCatalog:
    def __init__(self, **pieces):
        self.pieces = pieces
        self.checked = {"d09_criteria": {"sha256": "a" * 64}}

    def load(self, key):
        return self.pieces[key]


class ConsolidationTest(unittest.TestCase):
    def test_hash_protects_files_and_absence_remains_visible(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / "proof.json"
            spec = {"proof": {"root": "archives", "path": path.name, "sha256": sha256(b"{}\n").hexdigest()}}
            catalog = Catalog(spec, root, root)
            self.assertEqual(historical(catalog, ("proof",), lambda _: {}),
                             {"status": "absent", "pieces_manquantes": ["proof"]})
            path.write_text('{"edited":true}\n', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "empreinte différente"):
                historical(catalog, ("proof",), lambda _: {})

    def test_statistical_failures_and_hidden_targets_cannot_be_omitted(self):
        verdicts = read_json(HERE.parents[1] / "docs/science/validation/series/h2-simnet-d02/verdict.json")
        valid = MemoryCatalog(d02_statistics=verdicts)
        self.assertEqual(statistical(valid)["verdict"], "echec")
        edited = copy.deepcopy(verdicts)
        edited["PS2"]["verdict"] = "pass"
        with self.assertRaisesRegex(ValueError, "échec statistique réservé modifié"):
            statistical(MemoryCatalog(d02_statistics=edited))
        del edited["MFS4"]
        with self.assertRaisesRegex(ValueError, "cible réservée D02 statistique omise"):
            statistical(MemoryCatalog(d02_statistics=edited))

    def test_public_simulation_cannot_be_reported_as_field_measurements(self):
        evidence = read_json(HERE.parents[1] / "docs/science/validation/series/h2-simnet/evidence.json")
        self.assertEqual(d01_public(MemoryCatalog(d01_public=evidence))["origine"], "simulation_publique")
        evidence["kind"] = "open_measurement"
        with self.assertRaisesRegex(ValueError, "nature H₂-SimNet incorrecte"):
            d01_public(MemoryCatalog(d01_public=evidence))

    def test_d05_must_keep_each_reserved_trajectory_complete(self):
        protocol = {"scenarios": {"holdout": [{"id": "normal", "samples": 7}, {"id": "peak", "samples": 10}]}}
        score = {"runs": [{"id": "normal", "frames": 1}, {"id": "peak", "frames": 10}]}
        with self.assertRaisesRegex(ValueError, "trajectoire ou créneau D05 omis"):
            d05(MemoryCatalog(d05_score=score, d05_protocol=protocol, d05_public={}))

    def test_d07_missing_case_and_incomplete_summary_stay_visible(self):
        tests = sorted(D07_TESTS)
        markers = ("Ran 16 tests in 0.012s\n\nOK\n"
                   "Refus vérifié (service d’autorisation D06 inaccessible)\n"
                   "Refus vérifié (autorisation D06 indisponible)\n"
                   "Attestation D07 v3 vérifiée et réécriture coordonnée refusée\n")
        lines = [f"{name} (test_connecteurs.ConnectorTest.{name}) ... ok\n" for name in tests]
        self.assertEqual(d07_protected(("".join(lines) + markers).encode())["status"], "verifie")
        old_trace = markers.rsplit("Attestation", 1)[0]
        prior = d07_protected(("".join(lines) + old_trace).encode())
        self.assertEqual(prior["status"], "incomplet")
        self.assertTrue(prior["test_droits_reels"])
        result = d07_protected(("".join(lines[1:]) + markers).encode())
        self.assertEqual(result["status"], "incomplet")
        self.assertEqual(result["tests_manquants"], [tests[0]])
        self.assertEqual(d07_protected(b"FAILED (errors=1)\n")["status"], "echec")

    def test_d08_one_missing_rejection_prevents_a_verdict(self):
        report = {"plan_antérieur": "D08 · " + "a" * 64, "plan_proposé": "D08 · " + "b" * 64,
                  "archive": "trace-d08", "réseau_sha256": "c" * 64,
                  "rejet_état_périmé": True, "rejet_renomination_future": True}
        self.assertEqual(d08_browser(json.dumps(report, indent=2).encode())["status"], "verifie")
        del report["rejet_renomination_future"]
        self.assertEqual(d08_browser(json.dumps(report).encode())["status"], "incomplet")

    def test_d09_failure_and_missing_restart_period_are_not_successes(self):
        criteria = read_json(HERE.parents[1] / "scripts/d09/criteres.json")
        catalog = MemoryCatalog(d09_criteria=criteria)
        report = {"schema": "gazflow-continuity/v1", "passed": False, "stage": "replay",
                  "criteria": criteria, "criteria_sha256": "a" * 64, "failure": "délai dépassé"}
        self.assertEqual(d09_current(json.dumps(report).encode(), catalog)["status"], "echec")
        report["passed"] = True
        with self.assertRaisesRegex(ValueError, "période D09 non calculée omise"):
            d09_current(json.dumps(report).encode(), catalog)

    def recovery_report(self):
        criteria = read_json(HERE.parents[1] / "scripts/d09/criteres.json")
        catalog = MemoryCatalog(d09_criteria=criteria)
        missing = criteria["missing_job_ids"][0]
        day = {"outputs": 24, "horizon_s": 86400, "blocks": 92,
               "input_sha256": "1" * 64, "blocks_sha256": "2" * 64, "result_sha256": "3" * 64}
        start = "2026-01-01T00:40:00Z"
        accepted = "c" * 64
        report = {"schema": "gazflow-continuity/v2", "passed": True, "stage": "complete",
                  "criteria": criteria, "criteria_sha256": "a" * 64, "attempts": 2,
                  "coverage_at_restart": {"complete": False, "requested_end_s": 86400,
                                          "last_durable_time_s": 7200, "blocks": 2},
                  "gap_at_restart": {"id": missing, "lookup_http": 404, "duration_s": 300,
                                     "start_utc": start, "accepted_input_sha256": accepted},
                  "network": {"before": "d" * 64, "during": "e" * 64, "after": "d" * 64,
                              "stale_submission": 409},
                  "reference": day, "resumed": day, "restored_inventory_sha256": "b" * 64,
                  "snapshot_inventory_sha256": "b" * 64, "inventory": {}, "loss_after_capture": {"jobs": [missing]},
                  "slots": {missing: {"reissued": True, "start_utc": start, "input_sha256": accepted},
                            **{f"slot-{n}": {"reissued": False} for n in range(8)}},
                  "connector": {"next_sequence": 41, "packets": 105, "unique": 100,
                                "mapping_sha256": ["1" * 64, "2" * 64, "1" * 64],
                                "pressure": ["fresh", "stale", "fresh"],
                                "invalid_unit_rejected": True, "restart_s": 1},
                  "protection": {"no_registry_rejected": True, "anonymous": 401, "reader_write": 403},
                  "read_recovery_s": 1, "day_recovery_s": 60, "max_submit_s": 1,
                  "budgets_met": {"read": True, "day": True, "ingest": True, "admission": True}}
        snapshot = {"jobs": 10, "blocks": 94, "audit": 19}
        report["inventory"] = {"snapshot": snapshot, "restored_offline": dict(snapshot),
                               "live_at_crash": {**snapshot, "jobs": 11, "audit": 20}}
        report["loss_after_capture"].update(blocks=[], audit=["20"])
        report.update(backup_s=1, restore_s=1, manifest={
            "format": "gazflow-sqlite-snapshot/v1", "sha256": "f" * 64,
            "evidence": {"protected": True, "connector_attestations": 1, "jobs": 10,
                         "audit_events": 19, "approvals": 0}})
        return report, catalog

    def test_d09_preserves_criteria_seal_and_requires_restored_attestation(self):
        report, catalog = self.recovery_report()
        self.assertEqual(d09_current(json.dumps(report).encode(), catalog)["status"], "incomplet")
        report["connector"]["attestation_restored"] = True
        self.assertEqual(d09_current(json.dumps(report).encode(), catalog)["status"], "verifie")
        report["criteria_sha256"] = "c" * 64
        with self.assertRaisesRegex(ValueError, "critères D09 différents"):
            d09_current(json.dumps(report).encode(), catalog)

    def test_d09_attestation_cannot_mask_a_different_revision_after_restart(self):
        report, catalog = self.recovery_report()
        report["connector"]["attestation_restored"] = True
        missing = report["gap_at_restart"]["id"]
        changes = [
            (("slots", missing, "input_sha256"), "f" * 64),
            (("slots", missing, "start_utc"), "2026-01-01T00:45:00Z"),
            (("loss_after_capture", "jobs"), []),
            (("network", "after"), "e" * 64),
            (("network", "stale_submission"), 202),
            (("connector", "mapping_sha256"), ["1" * 64, "2" * 64, "2" * 64]),
            (("connector", "pressure"), ["fresh", "stale", "stale"]),
        ]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "d09.json"
            for keys, value in changes:
                with self.subTest(field=keys):
                    changed = copy.deepcopy(report)
                    target = changed
                    for key in keys[:-1]:
                        target = target[key]
                    target[keys[-1]] = value
                    path.write_text(json.dumps(changed), encoding="utf-8")
                    check = recent(path, lambda raw: d09_current(raw, catalog))
                    self.assertEqual(check["status"], "incomplet")

    def test_browser_log_must_have_one_uncontradicted_terminal_record(self):
        valid = {"authenticatedRoles": ["reader", "editor", "validator"], "acceptedSteps": 1463,
                 "campaignBlocks": 92, "approvalReadBack": True, "preparationRoleControls": True,
                 "loginAfterReturning": True}
        line = json.dumps(valid) + "\n"
        marker = "e" * 64 + "  /build/debug/gazflow-back\n"
        self.assertEqual(d06_browser((marker + line).encode())["server_sha256"], "e" * 64)
        self.assertIsNone(d06_browser(line.encode())["server_sha256"])
        for change in ({"approvalReadBack": 1}, {"loginAfterReturning": False}, {"preparationRoleControls": False},
                       {"authenticatedRoles": ["reader", "editor", "editor"]}, {"campaignBlocks": 91},
                       {"campaignBlocks": False}, {"acceptedSteps": -1}, {"passed": False}):
            self.assertEqual(d06_browser(json.dumps({**valid, **change}).encode())["status"], "incomplet")
        for text in (marker, line + line, marker + marker + line, "bad  /build/debug/gazflow-back\n" + line,
                     line + "unfinished", line.replace("{", '{"approvalReadBack": false, ')):
            self.assertEqual(d06_browser(text.encode())["status"], "incomplet")
        self.assertEqual(d06_browser(("TimeoutError\n" + line).encode())["status"], "echec")

    def test_optional_d06_and_release_identity(self):
        report, catalog = self.recovery_report()
        report["server_sha256"] = "e" * 64
        report["connector"]["attestation_restored"] = True
        d06 = {"authenticatedRoles": ["reader", "editor", "validator"], "acceptedSteps": 16,
               "campaignBlocks": 1, "approvalReadBack": True, "preparationRoleControls": True,
               "loginAfterReturning": True}
        d08 = {"plan_antérieur": "D08 · " + "a" * 64, "plan_proposé": "D08 · " + "b" * 64,
               "archive": "transient-" + "0" * 32, "réseau_sha256": "c" * 64,
               "rejet_état_périmé": True, "rejet_renomination_future": True}
        marker = "e" * 64 + "  /build/debug/gazflow-back\n"
        with tempfile.TemporaryDirectory() as directory:
            p6, p7, p8, p9 = [Path(directory) / str(n) for n in range(6, 10)]
            p7.write_text("".join(f"{test} (case) ... ok\n" for test in sorted(D07_TESTS)) +
                          "Ran 16 tests in 0.1s\nOK\nRefus vérifié (service d’autorisation D06 inaccessible)\n"
                          "Refus vérifié (autorisation D06 indisponible)\n"
                          "Attestation D07 v3 vérifiée et réécriture coordonnée refusée\n", encoding="utf-8")
            p8.write_text(json.dumps(d08))
            p9.write_text(json.dumps(report))

            def check(path=p6, strict=True):
                return current_evidence(catalog, p7, p8, p9, path, strict)

            complete = "verifications_courantes_completes"
            self.assertTrue(check(None, False)[complete])
            self.assertFalse(check(None)[complete])
            self.assertFalse(check(p6, False)[complete])
            p6.write_text(marker + json.dumps(d06))
            self.assertFalse(check()[complete])  # D08 has no executable digest.
            for suffix in ("1", "2"):
                d08.update({"plan_proposé": "D08 · " + suffix * 64, "archive": "transient-" + suffix * 32})
                p8.write_text(marker + json.dumps(d08, indent=2))
                self.assertTrue(check()[complete])
            p8.write_text(p8.read_text() + "\n" + json.dumps(d08))
            self.assertFalse(check()[complete])
            p8.write_text(marker + json.dumps(d08))
            p6.write_text(json.dumps(d06))
            self.assertFalse(check()[complete])
            p6.write_text(marker + json.dumps(d06))
            p9.write_text(json.dumps({**report, "server_sha256": "f" * 64}))
            self.assertEqual(check()["rapprochement_serveur"]["status"], "echec")
            self.assertFalse(check(None, False)[complete])
            p9.write_text(json.dumps({**report, "server_sha256": "invalid"}))
            self.assertFalse(check()[complete])
            del report["server_sha256"]
            p9.write_text(json.dumps(report))
            self.assertFalse(check()[complete])

    def test_proposal_replays_require_distinct_runs_and_unapproved_reviews(self):
        runs = ["transient-" + str(i) * 32 for i in range(3)]
        uuid = "28a0515c-7901-4f97-8ac3-ae35e528909b"
        replay = {"variante_id": uuid, "calcul_id": "c10-" + uuid, "exécutions": runs[1:],
                  "zip_sha256": "a" * 64, "demande_sha256": "b" * 64, "calendrier_sha256": "c" * 64,
                  "projections_sha256": "d" * 64, "bilan_sha256": "e" * 64,
                  "approbations": [{"run_id": key, "revision_sha256": str(i) * 64, "approval": None}
                                   for i, key in enumerate(runs)]}
        source = {"plan_antérieur": "D08 · " + "1" * 64, "plan_proposé": "D08 · " + "2" * 64,
                  "archive": runs[0], "réseau_sha256": "3" * 64,
                  "rejet_état_périmé": True, "rejet_renomination_future": True}

        def read(extra, strict=True):
            raw = json.dumps({**source, **extra}, indent=2, ensure_ascii=False).encode()
            return d08_browser(raw, strict)["status"]

        self.assertEqual(read({}, False), "verifie")
        self.assertEqual(read({}), "incomplet")
        self.assertEqual(read({"rejeu_proposition": replay}), "verifie")
        unprotected = {"rejeu_proposition": {**replay, "approbations": None}}
        self.assertEqual(read(unprotected, False), "verifie")
        self.assertEqual(read(unprotected), "incomplet")
        for field, invalid in [("exécutions", runs[:2]), ("exécutions", runs[1:2] * 2),
                               ("variante_id", "abc"), ("calcul_id", uuid), ("bilan_sha256", "bad"),
                               ("approbations", replay["approbations"][::-1])]:
            self.assertEqual(read({"rejeu_proposition": {**replay, field: invalid}}, False), "incomplet")
        replay["approbations"][0]["approval"] = {"actor": "validator"}
        self.assertEqual(read({"rejeu_proposition": replay}), "incomplet")

    def test_restore_cannot_claim_approval_from_a_count_or_actor(self):
        report, catalog = self.recovery_report()
        report["connector"]["attestation_restored"] = True
        report["manifest"]["evidence"]["approvals"] = 1
        for proof in (None, {"actor": "d07-validator", "audit_id": 1}):
            if proof:
                report["approved_decision"] = proof
            for strict in (False, True):
                with self.subTest(proof=proof, strict=strict), self.assertRaises((KeyError, ValueError)):
                    d09_current(json.dumps(report).encode(), catalog, strict=strict)

    def test_strict_check_requires_a_real_restoration_record(self):
        report, catalog = self.recovery_report()
        report["connector"]["attestation_restored"] = True
        report["server_sha256"] = "1" * 64
        valid = d09_current(json.dumps(report).encode(), catalog, strict=True)
        self.assertEqual(valid["restauration_protegee"]["approbations_dans_capture"], 0)
        for keys, value in [(("manifest", "evidence", "protected"), False),
                            (("manifest", "evidence", "connector_attestations"), 0),
                            (("inventory", "restored_offline", "audit"), 0),
                            (("inventory", "live_at_crash", "blocks"), 200),
                            (("restore_s",), -1)]:
            changed = copy.deepcopy(report)
            target = changed
            for key in keys[:-1]:
                target = target[key]
            target[keys[-1]] = value
            with self.assertRaises(ValueError):
                d09_current(json.dumps(changed).encode(), catalog, strict=True)


if __name__ == "__main__":
    unittest.main()
