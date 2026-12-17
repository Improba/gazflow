"""Counterexamples for D09 admission attribution and startup identity."""
import unittest

from admission import annotate, check_ready


class AdmissionTests(unittest.TestCase):
    def setUp(self):
        self.binary = "f"*64
        self.ready = "API disponible sur http://localhost:42\n"
        self.engine = f"engine-identity-us 6500000 {self.binary}\n"
        self.submit = "admission-us 10 20 30 40 50 60 70\n"
        self.rows = [{"id": "test", "client_s": .001}]

    def test_digest_cost_before_first_job(self):
        report = annotate(self.engine+self.ready+self.submit, self.binary, self.rows, 6.7)
        check_ready(report)
        self.assertEqual(self.rows[0]["server_us"]["queue_write"], 10)
        self.assertEqual(report["engine_identity_s"], 6.5)
        self.assertAlmostEqual(self.rows[0]["outside_handler_s"], .00093)

    def test_lazy_initialization_is_not_a_ready_server(self):
        report = annotate(self.ready+self.engine+self.submit, self.binary, self.rows, .02)
        with self.assertRaises(ValueError):
            check_ready(report)

    def test_refuses_missing_duplicated_or_inconsistent_timing(self):
        for log in (self.engine+self.ready, self.engine*2+self.ready+self.submit,
                    self.engine+self.ready+self.submit*2,
                    self.engine+self.ready+self.submit.replace(" 20 ", " 5 "),
                    self.engine+self.ready+self.submit.replace(" 70", " 8000"),
                    self.engine.replace("f"*64, "a"*64)+self.ready+self.submit):
            with self.subTest(log=log), self.assertRaises(ValueError):
                annotate(log, self.binary, self.rows, 7.0)
