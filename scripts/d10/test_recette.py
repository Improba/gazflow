"""Contre-essais de la consolidation D10."""

import copy
from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest

from recette import (Catalog, D07_TESTS, HERE, d05, d07_protected, d08_browser, d09_current,
                     d01_public, historical, read_json, recent, statistical)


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
        day = {"outputs": 24, "horizon_s": 86400}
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


if __name__ == "__main__":
    unittest.main()
