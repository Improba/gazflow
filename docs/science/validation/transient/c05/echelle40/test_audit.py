"""Contrôles négatifs du rejeu stationnaire et de la trace des hypothèses."""
from copy import deepcopy
import json
import os
from pathlib import Path
import unittest

from audit import day_summary, evaluate, strict_cuts, violations


class Echelle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dat = Path(os.environ["DAT"])
        cls.original = json.loads(Path(os.environ["E40_ORIGINAL"]).read_text())
        cls.replay = json.loads(Path(os.environ["E40_REPLAY"]).read_text())

    def test_strict_cut_and_modified_graph(self):
        report = strict_cuts(self.dat)
        self.assertEqual(report["outside_strict"],
                         ["sink_10", "sink_178", "sink_929", "sink_930", "sink_931"])
        self.assertEqual(report["outside_activated"], [])

    def test_original_limits_refuse_converged_state(self):
        report = evaluate(self.dat, self.original)
        self.assertFalse(report["accepted"])
        self.assertTrue(report["original"])
        self.assertEqual(report["original"], report["adjusted"])

    def test_declared_edits_and_cdf_departures(self):
        report = evaluate(self.dat, self.replay)
        self.assertTrue(report["accepted"])
        self.assertFalse(report["adjusted"])
        self.assertEqual(report["cdf"]["absent"], ["valve_22"])
        deviations = {row["object"]: row for row in report["cdf"]["departures"]}
        for key in ("controlValve_28", "controlValve_110"):
            self.assertIn("internal_bypass", deviations[key]["differences"])

    def test_missing_edit_refuses_replay(self):
        bad = deepcopy(self.replay)
        bad["adjustments"] = [row for row in bad["adjustments"] if row["object"] != "sink_670"]
        self.assertFalse(evaluate(self.dat, bad)["accepted"])

    def test_pressure_edit_has_to_name_published_bound(self):
        point = ("pipe_2", "/pressure_max_pa_abs", 1550000., 1500000., 1, 1.)
        with self.assertRaisesRegex(ValueError, "bornes éditées"):
            violations([point], [dict(object="pipe_2", path=point[1], before=1540000., after=1600000.)])

    def test_missing_delivery_is_rejected(self):
        bad = deepcopy(self.replay)
        bad["result"]["injection"]["sink_178"] = 0.
        with self.assertRaisesRegex(ValueError, "bilan, service ou convergence"):
            evaluate(self.dat, bad)

    def test_an_interrupted_day_has_no_verdict_of_coverage(self):
        day = dict(elapsed_s=2., initial_mass_kg=3000., steps=[dict(
            t_s=300., detailed=True, linepack_kg=2995., cumulative_balance_kg=0.,
            step_balance_kg=0., net_boundary_kg=-5., q_110_kg_s=.2,
            high_nodes=0, high_pipes=0, low_nodes=0)], refusal={"reason": "interruption"})
        report = day_summary(day)
        self.assertFalse(report["pressure_mass_and_coverage"])
        self.assertEqual(report["last_s"], 300.)
        self.assertEqual(report["stock_change_kg"], -5.)

    def test_broken_pipe_momentum_is_rejected(self):
        bad = deepcopy(self.replay)
        key = next(key for key, faces in bad["result"]["internal"].items() if faces)
        bad["result"]["internal"][key][0] += 5000.
        with self.assertRaisesRegex(ValueError, "équation des conduites"):
            evaluate(self.dat, bad)


if __name__ == "__main__":
    unittest.main()
