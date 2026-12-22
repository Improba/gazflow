import json
from pathlib import Path
import unittest

from controler import FLOW_KG_S, PRESSURE_PA, deviation

HERE = Path(__file__).resolve().parent
RESULT = json.loads((HERE / "resultats.json").read_text())
OLD = json.loads((HERE.parent / "regimes54/controle.json").read_text())


def row(t=100., p=5e6, q=10.):
    return dict(event="sample", time_s=t, p={"n": p}, q={"c": q})


class Report(unittest.TestCase):
    def test_deviation_limits(self):
        self.assertTrue(deviation([row()], [row(p=5e6 + PRESSURE_PA/2)])["within"])
        self.assertFalse(deviation([row()], [row(p=5e6 + 2*PRESSURE_PA)])["within"])
        self.assertFalse(deviation([row()], [row(q=10 - 2*FLOW_KG_S)])["within"])

    def test_missing_step_shifted_clock_or_element(self):
        with self.assertRaises(ValueError):
            deviation([row(), row(200.)], [row()])
        with self.assertRaises(ValueError):
            deviation([row()], [row(101.)])
        other = row()
        other["p"] = {"m": 5e6}
        with self.assertRaises(ValueError):
            deviation([row()], [other])

    def test_published_balances(self):
        self.assertTrue(RESULT["accepted"])
        self.assertEqual(set(RESULT["grids_s"]), {"100", "90"})
        self.assertEqual(RESULT["threshold_kg"], 1e-7)
        for grid in RESULT["grids_s"].values():
            accounts = [grid["day1"], *grid["day2"].values(), *grid["full"].values()]
            self.assertEqual(len(accounts), 5)
            for account in accounts:
                self.assertEqual(account["failures"], [])
                for key in ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg"):
                    self.assertLessEqual(abs(account[key]), RESULT["threshold_kg"])
            for moved in grid["deviation"].values():
                self.assertLessEqual(moved["pressure_pa"], PRESSURE_PA)
                self.assertLessEqual(moved["flow_kg_s"], FLOW_KG_S)

    def test_same_clock_as_the_refused_replay(self):
        for name, run in OLD["grids_s"]["100"]["executions"].items():
            for key in ("steps", "rejected", "changes"):
                self.assertEqual(run[key], RESULT["grids_s"]["100"]["executions"][name][key])

    def test_choices_agree_between_grids(self):
        choices = [[(s["premium_eur_kg"], s["nominal"], s["minimax"]) for s in grid["scoring"]]
                   for grid in RESULT["grids_s"].values()]
        self.assertEqual(*choices)
        self.assertEqual([c[1] for c in choices[0]], ["quarter", "hold", "hold"])


if __name__ == "__main__":
    unittest.main()
