"""Rejeu local des deux études et contrôles négatifs."""

import json
import os
from pathlib import Path
import unittest

import bilans
import delais


def saved(name):
    return json.loads((delais.HERE / name).read_bytes())


class TravelTests(unittest.TestCase):
    def test_censoring(self):
        ref = dict(time_us=10, sensitivity_us=[9, 11])
        hit = dict(time_us=28, sensitivity_us=[27, 29])
        missing = dict(time_us=None, sensitivity_us=[30, None])
        cases = [
            (hit, 16, "paired", -2, False, False),
            (hit, 15, "paired", -3, True, False),
            (hit, 20, "paired", 2, False, False),
            (hit, 21, "model_censored", 2, False, False),
            (missing, 12, "observation_censored", -8, True, False),
            (missing, 25, "both_censored", 0, False, False),
        ]
        for target, delay, kind, difference, early, late in cases:
            self.assertEqual(delais.compare(ref, target, delay, 30),
                             dict(kind=kind, difference_us=difference, early=early, late=late))
        self.assertTrue(delais.compare(ref, hit, 21, 40)["late"])
        with self.assertRaises(ValueError):
            delais.compare(ref, hit, 12, 27)

    def test_rebound(self):
        times = [-45000, -5000, 0, 10, 20, 30]
        levels = delais.crossings(times, [51, 51, 51, 48, 51, 47])["levels"]
        self.assertAlmostEqual(levels[0]["time_us"], 20 / 3)
        self.assertEqual(levels[0]["returns"], 1)
        self.assertEqual(levels[0]["sensitivity_us"], [0, 30])
        self.assertEqual(levels[1]["sensitivity_us"], [20, None])
        self.assertIsNone(levels[1]["time_us"])

    def test_report_and_horizon(self):
        data = saved("delais.json")
        source, x, obs = data["source"], data["positions_m"], data["observations"]
        delais.sealed(delais.HERE / "protocole.md", source["protocol_sha256"])
        reports = delais.evaluate(source, x, obs)
        self.assertEqual(reports, data["summary"])
        self.assertEqual(len(reports), 6)
        for report in reports:
            self.assertEqual(report["counts"],
                             dict(paired=42, observation_censored=4, both_censored=9))
        self.assertEqual(reports[2]["before_lower"], 13)
        self.assertAlmostEqual(reports[2]["clipped_mae_us"], 4729.598, places=3)
        source["window_us"][1] = 180000
        with self.assertRaisesRegex(ValueError, "réflexion"):
            delais.evaluate(source, x, obs)

    @unittest.skipUnless(os.getenv("AZOTE_XLSX"), "classeur SINTEF externe")
    def test_workbook(self):
        result = delais.calculate(Path(os.environ["AZOTE_XLSX"]))
        self.assertEqual(result, saved("delais.json"))


class BalanceTests(unittest.TestCase):
    def test_convergence_and_fluxes(self):
        cases = bilans.calculate()
        self.assertEqual(len(cases), 6)
        ref = saved("../reference.json")["balances"][-1]
        for case in cases:
            grids = case["grids"]
            fine = grids[-1]
            for key, limit in (("residual_kg", 3e-7), ("residual_kg_m_s", 1.5e-4),
                               ("residual_j", 0.1)):
                for coarse, refined in zip(grids, grids[1:]):
                    self.assertLess(abs(refined[key]), abs(coarse[key]) / 3.5)
                self.assertLess(abs(fine[key]), limit)
            # Une substitution de l'énergie interne à l'enthalpie perd p/rho.
            self.assertGreater(abs(fine["residual_j"] - fine["pressure_work_j"]), 80000)
            self.assertLess(abs(fine["sonic_error_m_s"]), 1e-5)
        ideal = cases[0]["grids"][-1]
        for name, key, tol in (("released_j", "released_j", .01),
                               ("released_kg", "released_kg", 1e-8),
                               ("final_kinetic_j", "kinetic_j", .1),
                               ("final_internal_j", "internal_j", .1),
                               ("impulse_n_s", "net_impulse_n_s", .00001)):
            self.assertAlmostEqual(ideal[name], ref[key], delta=tol)

    def test_boundary(self):
        model = saved("../gaz_reel.json")["results"][0]
        par = saved("../reference.json")["inputs"]
        with self.assertRaisesRegex(ValueError, "débouché"):
            bilans.balances(dict(model, critical_pa=2e6), par, 256)
        with self.assertRaisesRegex(ValueError, "sortie sonique"):
            bilans.balances(model, dict(par, back_pa=2e6), 256)


if __name__ == "__main__":
    unittest.main()
