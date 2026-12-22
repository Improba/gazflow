import json
from pathlib import Path
import unittest

from controler import (MIDNIGHT_PA, MIDNIGHT_SHA, READINGS, TRUTH, check_tracking, matin,
                       state_error)

RESULT = json.loads((Path(__file__).resolve().parent / "resultats.json").read_text())


class Estimate(unittest.TestCase):
    def test_state_error_is_signed_and_located(self):
        truth = dict(linepack_kg=10., p=dict(a=5., b=7.))
        self.assertEqual(state_error(dict(linepack_kg=8., p=dict(a=6., b=4.)), truth),
                         dict(linepack_kg=-2., largest_pressure_pa=-3., node="b"))

    def test_another_midnight_state_is_refused(self):
        header = dict(event="initial", trial="suivi", offset_s=matin.CUT, archive_sha256=MIDNIGHT_SHA)
        with self.assertRaises(ValueError):
            check_tracking(header, READINGS["compte"], b"autre")

    def test_readings_never_equal_the_truth(self):
        for readings in READINGS.values():
            self.assertTrue(all(a != b for a, b in zip(readings, TRUTH, strict=True)))
        self.assertNotEqual(MIDNIGHT_PA, 4790250.)

    def test_published_choice(self):
        error = {k: abs(r["state_error"]["linepack_kg"]) for k, r in RESULT.items()}
        self.assertLess(20*error["compte"], error["aveugle"])
        for case in RESULT.values():
            forecast = case["forecast"]
            self.assertEqual(len(forecast["admissible"]), 3)
            self.assertFalse(any(r["failures"] for r in forecast["runs"].values()))
            self.assertEqual(case["verdict"], matin.judge(
                forecast, json.loads((matin.HERE / "resultats.json").read_text())["actual"]))
            for row in case["verdict"]:
                self.assertEqual(row["choice"], dict(nominal="decaler", minimax="decaler"))
                self.assertEqual(row["confirmed"], dict(nominal=True, minimax=True))


if __name__ == "__main__":
    unittest.main()
