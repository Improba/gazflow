"""Contrôles autonomes et confrontation optionnelle aux deux archives externes."""

import json
import os
from pathlib import Path
import tempfile
import unittest

import bukacek as b


class BukacekTests(unittest.TestCase):
    def test_iapws(self):
        # IAPWS SR1-86(1992), tableau 1, pressions en Pa.
        self.assertAlmostEqual(b.psat(273.16), 611.657, delta=0.001)
        self.assertAlmostEqual(b.psat(373.1243), 101325, delta=0.5)
        self.assertEqual(b.psat(647.096), 22064000)

    def test_units(self):
        self.assertAlmostEqual(b.PSI, 6894.757, places=3)
        self.assertAlmostEqual(b.DRY_FACTOR, 16.01846 * 101325 / 101353 *
                               (288.70556 / 273.15), delta=0.0001)
        # 373,1243 K = 211,95374 °F. Pression du tableau IAPWS à 0,5 Pa près.
        expected = 47484 * 101325 / 1e7 + 10**(6.69449 - 3083.87 / 671.55374)
        self.assertAlmostEqual(b.saturation(373.1243, 1e7), expected, delta=0.003)

    def test_domain(self):
        for t, p in [(283.89, 5e6), (512, 5e6), (300, 1e5), (300, 69e6),
                     (300, float("nan")), (b.T_MAX, b.P_MIN)]:
            with self.assertRaises(ValueError):
                b.saturation(t, p)
        for t, p in [(b.T_MIN, b.P_MIN), (b.T_MAX, b.P_MAX)]:
            self.assertGreater(b.saturation(t, p), 0)

    def test_inversion(self):
        for t in (b.T_MIN, 310, 340):
            self.assertAlmostEqual(b.invert(6e6, b.saturation(t, 6e6)), t, places=8)
        report = b.compare([(280, 6000, 0.001), (310, 6000, 0.00001)])
        self.assertEqual((report["outside"], report["unbracketed"]), (1, 1))
        self.assertEqual(report["content_percent"]["count"], 1)
        self.assertEqual(report["temperature_k"]["count"], 0)

    def test_changed_archive(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "je400684k.json").write_text("{}")
            with self.assertRaisesRegex(ValueError, "empreinte"):
                b.calculate(Path(tmp))

    @unittest.skipUnless(os.getenv("ROSEE"), "archives ThermoML externes")
    def test_replay(self):
        report = b.calculate(Path(os.environ["ROSEE"]))
        self.assertEqual(report, json.loads(Path(__file__).with_name("resultats.json").read_bytes()))
        self.assertEqual(report["frost"]["outside"], 6)
        self.assertEqual(report["fonseca"]["outside"], 0)
        self.assertEqual(report["fonseca"]["unbracketed"], 1)
        self.assertEqual(report["fonseca"]["temperature_k"]["count"], 5)
        rows = b.table(b.source(Path(os.environ["ROSEE"]), b.FROST)[0])
        for (t, _), (_, p) in rows.items():
            self.assertEqual(t > 284.01, b.T_MIN <= t <= b.T_MAX)
            self.assertTrue(b.P_MIN <= p * 1000 <= b.P_MAX)


if __name__ == "__main__":
    unittest.main()
