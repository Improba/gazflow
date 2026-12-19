import json
from tempfile import TemporaryDirectory
from pathlib import Path
import unittest

import receipt


class ReceiptTest(unittest.TestCase):
    def setUp(self):
        hashes, comparison = receipt.contract()
        seals = comparison["source_sha256"]
        cases = {"cases_sha256": hashes[receipt.CASES.name]}
        cold = dict(free_water="condensation_possible", hydrate="possible", baseline_rows=[9, 10],
                    equilibrium_estimate_k=280.52324324324326,
                    equilibrium_bracket_k=[280.14000000000004, 281.14])
        valid = dict(comparison, **cases, diagnostics={
            "01_cold": cold,
            "02_near_boundary": cold | {"hydrate": "indeterminate", "reason": "hydrate_boundary_overlap"},
            "03_warm": cold | {"free_water": "above_dew_point", "hydrate": "above_boundary"},
            "04_conflict": receipt.UNAVAILABLE | {"reason": "conflicting_reference"},
            "05_missing_humidity": receipt.UNAVAILABLE | {"reason": "missing_humidity"},
        })
        failure = dict(cases, diagnostics=dict.fromkeys(receipt.OUTCOMES, receipt.UNAVAILABLE))
        self.evidence = dict(schema=receipt.SCHEMA, input_sha256=hashes, source_before_sha256=dict(seals),
                             source_after_sha256=dict(seals), runs={
            "valid": self.entry(0, seals, valid),
            "missing": self.entry(1, seals | {receipt.DATASET: None},
                                  failure | {"error": f"[Errno 2] No such file: 'cache/{receipt.DATASET}'"}),
            "altered": self.entry(1, seals | {receipt.REFERENCES: receipt.ALTERED_REFERENCES},
                                  failure | {"error": f"{receipt.REFERENCES}: SHA-256 mismatch"}),
            "reopened": self.entry(0, seals, valid),
        })

    def entry(self, status, seals, output):
        return dict(status=status, cache_sha256=dict(seals), stdout=json.dumps(output), stderr="")

    def test_receipt_requires_four_statuses(self):
        self.assertEqual(receipt.check(self.evidence)["statuses"],
                         {"valid": 0, "missing": 1, "altered": 1, "reopened": 0})
        self.evidence["runs"]["altered"]["status"] = 0
        with self.assertRaisesRegex(ValueError, "Statut"):
            receipt.check(self.evidence)

    def test_missing_and_changed_archives_cannot_be_substituted(self):
        self.evidence["runs"]["missing"]["cache_sha256"][receipt.DATASET] = "0" * 64
        with self.assertRaisesRegex(ValueError, "Empreintes du cache"):
            receipt.check(self.evidence)

    def test_missing_humidity_and_unavailable_model_have_distinct_reasons(self):
        run = self.evidence["runs"]["missing"]
        output = json.loads(run["stdout"])
        output["diagnostics"]["05_missing_humidity"]["reason"] = "missing_humidity"
        run["stdout"] = json.dumps(output)
        with self.assertRaisesRegex(ValueError, "Refus incomplet"):
            receipt.check(self.evidence)

    def test_wide_hydrate_enclosure_is_not_an_accepted_trace(self):
        run = self.evidence["runs"]["valid"]
        output = json.loads(run["stdout"])
        output["diagnostics"]["02_near_boundary"]["equilibrium_bracket_k"][1] = 282.0
        run["stdout"] = json.dumps(output)
        with self.assertRaisesRegex(ValueError, "Encadrement différent"):
            receipt.check(self.evidence)

    def test_reopening_must_reproduce_the_same_output(self):
        self.evidence["runs"]["reopened"]["stdout"] += "\n"
        with self.assertRaisesRegex(ValueError, "sortie initiale"):
            receipt.check(self.evidence)

    def test_archive_provenance_change_is_detected(self):
        self.evidence["source_after_sha256"][receipt.REFERENCES] = "0" * 64
        with self.assertRaisesRegex(ValueError, "originaux"):
            receipt.check(self.evidence)

    def test_replay_does_not_fetch_missing_originals(self):
        with TemporaryDirectory() as folder:
            with self.assertRaisesRegex(ValueError, "archives d’origine scellées"):
                receipt.replay(Path(folder))
            self.assertEqual(list(Path(folder).iterdir()), [])
