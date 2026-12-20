import copy
from hashlib import sha256
from pathlib import Path
import tempfile
import unittest

from check import CASES, EXPECTED, FIELDS, read_report, verify


class CheckTest(unittest.TestCase):
    def setUp(self):
        self.cases_bytes = CASES.read_bytes()
        tracks = {
            name: {
                "outcome": copy.deepcopy(outcome),
                "used_observations": list(used),
                "positions": [dict(zip(FIELDS, row, strict=True)) for row in positions],
            }
            for name, (outcome, used, positions) in EXPECTED.items()
        }
        self.report = {
            "schema": "gazflow-r17-report/v1",
            "model": "prescribed_speed_only",
            "cases_sha256": sha256(self.cases_bytes).hexdigest(),
            "runs": [{"case": name, "track": track} for name, track in tracks.items()],
        }
        self.tracks = tracks

    def check(self):
        return verify(self.report, self.cases_bytes)

    def test_exact_oracle_accepted(self):
        self.assertTrue(self.check()["passed"])

    def test_wrong_local_position_and_arrival_time_are_reported(self):
        linear = self.tracks["linear"]["positions"]
        linear[2]["offset_m"] = 2800  # Offset mistakenly counted from junction.
        linear[-1]["time_s"] = 6001
        result = self.check()
        self.assertFalse(result["passed"])
        self.assertEqual(result["cases"]["linear"]["max_errors"], {
            "time_s": 1, "offset_m": 2400, "distance_m": 0,
        })

    def test_fictitious_branch_decision_is_rejected(self):
        track = self.tracks["late_observation"]
        track["outcome"] = {"status": "received"}
        track["used_observations"] = [0]
        result = self.check()
        self.assertFalse(result["passed"])
        self.assertEqual(result["cases"]["late_observation"]["errors"], [
            "verdict ou candidats", "observations utilisées",
        ])

    def test_candidate_coverage_and_partial_trace_are_checked(self):
        self.tracks["ambiguous"]["outcome"]["candidates"].pop()
        self.tracks["reversal_at_tee"]["positions"].pop(2)
        result = self.check()
        self.assertFalse(result["passed"])
        self.assertIn("verdict ou candidats", result["cases"]["ambiguous"]["errors"])
        self.assertIn("couverture des positions, 3/4", result["cases"]["reversal_at_tee"]["errors"])

    def test_fingerprint_and_complete_case_set_are_checked(self):
        self.report["cases_sha256"] = "0" * 64
        self.report["runs"][0] = self.report["runs"][1]
        result = self.check()
        self.assertFalse(result["passed"])
        self.assertEqual(result["errors"], ["empreinte des entrées", "essai inconnu ou répété, ambiguous"])
        self.assertEqual(result["cases"]["linear"]["errors"], ["trace manquante ou invalide"])

    def test_json_booleans_cannot_replace_numbers(self):
        self.tracks["observed"]["used_observations"] = [False]
        self.tracks["observed"]["positions"][0]["time_s"] = False
        result = self.check()
        self.assertFalse(result["passed"])
        self.assertEqual(result["cases"]["observed"]["errors"], [
            "observations utilisées", "point 1, time_s invalide",
        ])

    def test_ambiguous_or_nonfinite_json_is_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "report.json"
            for text in ('{"runs": [], "runs": []}', '{"time_s": NaN}'):
                with self.subTest(text=text):
                    path.write_text(text, encoding="utf-8")
                    with self.assertRaises(ValueError):
                        read_report(path)
