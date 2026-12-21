"""Contrôles de la lecture graphique et de l'appariement des thermocouples."""

import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import numpy as np

import colburn
from temperatures import compare, replace_once, sensor_response


class FilmTest(unittest.TestCase):
    def test_strict_threshold_and_exponent(self):
        # D=1, rho=1 et mu=1 donnent Re=v. On impose Pr=1.
        self.assertEqual(colburn.film_coefficient(10_000, 1, 1, 1, 1, 1), (0., 10_000))
        h1, _ = colburn.film_coefficient(20_000, 1, 1, 1, 1, 1)
        h2, _ = colburn.film_coefficient(40_000, 1, 1, 1, 1, 1)
        self.assertAlmostEqual(h1, .023*20_000**.8)
        self.assertAlmostEqual(h2/h1, 2**.8)
        self.assertEqual(colburn.film_coefficient(-20_000, 1, 1, 1, 1, 1)[0], h1)

    def test_archive_figure4_and_constant_model(self):
        report = colburn.main()
        self.assertEqual(len(report["samples"]), 57)
        self.assertEqual(report["below_lower_observation"], 57)
        self.assertGreater(report["minimum_envelope_deficit_h"], 20)
        self.assertEqual(len(report["crossings_at_25_m_s"]), 3)
        for cycle in report["crossings_at_25_m_s"]:
            self.assertLess(abs(cycle["fall_minus_rise_h"]), cycle["measured_margins_sum"])
        self.assertEqual(report["mean_transfer"]["compared"], 12)
        self.assertEqual(report["mean_transfer"]["lower_ratio_above_one"], 8)

    def test_reject_row_off_axis(self):
        with TemporaryDirectory() as work:
            path = Path(work)/"read.csv"
            path.write_text("repere_ms,x_px,vitesse_y_px,convection_y_px\n10,223,500,700\n")
            with self.assertRaisesRegex(ValueError, "Lecture incohérente"):
                colburn.parse_points(path)


class ThermometerTest(unittest.TestCase):
    def test_response_of_constant_and_ramp(self):
        time = np.linspace(0, .1, 101)
        ramp = 30-10*time
        lag = .03
        constant = np.full_like(time, 30)
        np.testing.assert_allclose(sensor_response(time, constant, lag), constant)
        expected = 30-10*(time-lag*(1-np.exp(-time/lag)))
        np.testing.assert_allclose(sensor_response(time, ramp, lag), expected, atol=1e-12)
        np.testing.assert_allclose(sensor_response(time, ramp, 0), ramp)

    def test_separate_origin_and_after_arrival(self):
        samples = np.array([[-45_000, 12], [-30_000, 11], [-5000, 10], [1000, 11],
                            [2000, 10], [3000, 8]])
        t = np.linspace(0, .01, 11)
        signal = 20 - 1000*t
        report = compare(samples, t, {"direct": signal}, -1000, 2000)["direct"]
        self.assertEqual(report["total"]["samples"], 3)
        self.assertEqual(report["total"]["peak_us"], 3000)
        self.assertAlmostEqual(report["total"]["mae_k"], 1/3)
        self.assertAlmostEqual(report["apres_arrivee"]["mae_k"], .5)
        with self.assertRaisesRegex(ValueError, "hors calcul"):
            compare(samples, t, {"direct": signal}, -1500)

    def test_archive_thermal_confrontation(self):
        path = Path(__file__).with_name("temperatures.json")
        results = json.loads(path.read_text())["results"]
        for grid in results.values():
            finite = grid["paroi_finie"]
            fixed = grid["paroi_imposee"]
            adiabatic = grid["adiabatique"]
            self.assertEqual(len(finite["gas"]), 23)
            self.assertEqual(len(finite["wall"]), 11)
            self.assertLess(abs(finite["joint_error_j"]), 1e-9*finite["heat_j"])
            for lag in ("0", "10", "30"):
                self.assertEqual(finite["averages"][lag]["total"]["samples"], 3887)
                errors = [case["averages"][lag]["apres_arrivee"] for case in (fixed, finite, adiabatic)]
                self.assertEqual([row["samples"] for row in errors], [1354]*3)
                self.assertLess(errors[0]["mae_k"], errors[1]["mae_k"])
                self.assertLess(errors[1]["mae_k"], errors[2]["mae_k"])

    def test_guard_on_source_substitution(self):
        self.assertEqual(replace_once("aa", "aa", "bb"), "bb")
        with self.assertRaisesRegex(ValueError, "Gabarit source"):
            replace_once("aa", "a", "b")


if __name__ == "__main__":
    unittest.main()
