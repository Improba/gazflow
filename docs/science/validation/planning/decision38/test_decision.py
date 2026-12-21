"""Refus et conventions économiques, sans XML ni journaux de calcul."""
from copy import deepcopy
import json
from pathlib import Path
import unittest

import decision582 as a


class Decision(unittest.TestCase):
    def setUp(self):
        self.tariff = json.loads((Path(__file__).parent / "hypothese.json").read_bytes())
        base = dict(opening_kg=10_000_000., closing_kg=10_000_000.,
                    opening_mwh_pcs=10_000_000. * a.PCS / a.J_MWH,
                    closing_mwh_pcs=10_000_000. * a.PCS / a.J_MWH, supply_kg=110., fuel_kg=10.)
        self.runs = {"hold": base, "half": dict(base, supply_kg=108., fuel_kg=8.)}

    def account(self):
        return a.economics(self.runs, self.tariff, "half")

    def test_included_fuel_and_break_even(self):
        self.assertEqual(self.account()["hold_minus_variant_eur"], 1.)
        self.tariff["operating_eur"]["raise"] = 1.
        self.assertIsNone(self.account()["decision"])
        self.tariff["operating_eur"]["raise"] = 1.01
        self.assertEqual(self.account()["decision"], "hold")

    def test_inventory_credit(self):
        row = self.runs["half"]
        row["supply_kg"] += .0625
        row["closing_kg"] += .0625
        row["closing_mwh_pcs"] = row["closing_kg"] * a.PCS / a.J_MWH
        self.assertEqual(self.account()["hold_minus_variant_eur"], 1.)
        self.tariff["terminal_eur_kg"] = 0.
        self.assertEqual(self.account()["hold_minus_variant_eur"], .96875)

    def test_refuse_even_common_drawdown(self):
        for key in ("closing_kg", "closing_mwh_pcs"):
            runs = deepcopy(self.runs)
            for row in runs.values():
                row[key] -= 1e-6
            with self.assertRaises(ValueError):
                a.check_stock(*runs.values())

    def test_incompatible_terminal_stocks(self):
        self.runs["half"]["closing_kg"] += 1.
        with self.assertRaises(ValueError):
            self.account()

    def test_bad_tariff(self):
        for bad in (None, float("nan"), -1., False):
            self.tariff["terminal_eur_kg"] = bad
            with self.assertRaises(ValueError):
                self.account()
        del self.tariff["terminal_eur_kg"]
        with self.assertRaises(ValueError):
            self.account()

    def test_same_total_different_clients(self):
        for step in (150, 300):
            base = {"a": [1.] * (86400 // step), "b": [1.] * (86400 // step)}
            self.assertEqual(a.check_service(base, base, step)["max_flow_delta_kg_s"], 0.)
            for delta in (1e-3, 5e-9):
                changed = deepcopy(base)
                for i in range(3600 // step):
                    changed["a"][i] += delta
                    changed["b"][i] -= delta
                with self.assertRaises(ValueError):
                    a.check_service(base, changed, step)

    def test_schedule(self):
        for trial, peak in zip(a.TRIALS, (4800000, 4900000, 4850000, 4825000)):
            self.assertEqual(a.target(trial, 10800), 4800000)
            self.assertEqual(a.target(trial, 16200), (4800000 + peak) / 2)
            self.assertEqual(a.target(trial, 32400), peak)
            self.assertEqual(a.target(trial, 43200), 4800000)
        header = {"trial": "raise", "gross_j_kg": a.PCS, "net_j_kg": a.PCI,
                  "stamp": {"boundaries_sha256": a.SCHEDULES["raise"],
                            "solver_options": {"step_control": {"max_seconds": 300}}},
                  "schedule": {"knots": [{"time_s": 21600,
                      "conditions": {"regulation": {a.VALVE: {a.SETTING: 4900000}}}}]}}
        a.check_program(header, 300)
        with self.assertRaises(ValueError):
            a.check_program(header, 150)
        for key in ("gross_j_kg", "net_j_kg"):
            with self.assertRaises(ValueError):
                a.check_program(dict(header, **{key: a.PCS / 10}), 300)
        header["schedule"]["knots"][0]["conditions"]["regulation"][a.VALVE][a.SETTING] -= 1.
        with self.assertRaises(ValueError):
            a.check_program(header, 300)

    def test_premium_triggers_reversal(self):
        window = a.premium_window((Path(__file__).parent / "sensibilite.json").read_bytes(), 300)
        self.runs["hold"]["premium_window_supply_kg"] = 20.
        self.runs["half"]["premium_window_supply_kg"] = 80.
        sensitivity = a.sensitivity(self.runs, self.tariff, "half", window)
        self.assertEqual(self.account()["decision"], "half")
        self.assertEqual(sensitivity["decision"], "hold")
        self.assertAlmostEqual(sensitivity["break_even_premium_eur_kg"], 1 / 60)
        self.assertAlmostEqual(sensitivity["hold_minus_variant_eur"], -.2)
        for override in ({"from_s": 1}, {"to_s": 0}, {"premium_eur_kg": -1}):
            with self.assertRaises(ValueError):
                a.premium_window(json.dumps(window | override), 300)

    def test_duplicate_tariff_key(self):
        with self.assertRaises(ValueError):
            a.read_tariff('{"terminal_eur_kg":0,"terminal_eur_kg":1}')

    def test_published_accounts(self):
        report = json.loads((Path(__file__).parent / "quarter300.json").read_bytes())
        self.assertEqual(report["failures"], [])
        self.assertEqual(report["max_pipe_closing_delta_kg"], 0.)
        runs = report["runs"]
        self.assertEqual(runs["hold"]["prefix_sha256"], runs["quarter"]["prefix_sha256"])
        for row in runs.values():
            self.assertTrue(row["accepted"])
            for name in ("supply", "delivery", "opening", "closing", "fuel"):
                self.assertEqual(row[name + "_mwh_pcs"], row[name + "_kg"] * a.PCS / a.J_MWH)
            residual = row["supply_kg"] - row["delivery_kg"] - row["fuel_kg"] - row["change_kg"]
            self.assertLessEqual(abs(residual), a.BAL)
            self.assertLessEqual(abs(row["solver_balance_kg"]), a.c12.L["absolute_cumulative_solver_balance_kg"])
        self.assertEqual(report["economics"], a.economics(runs, self.tariff, "quarter"))
        raw = (Path(__file__).parent / "sensibilite.json").read_bytes()
        scenario = a.sensitivity(runs, self.tariff, "quarter", a.premium_window(raw, 300))
        self.assertEqual(report["sensitivity"], dict(scenario, sha256=a.sha256(raw).hexdigest()))

    def test_stricter_settings_are_distinct(self):
        opts = {"relative_tolerance": 1e-8, "step_control": {"max_seconds": 150}}
        header = {"trial": "quarter", "gross_j_kg": a.PCS, "net_j_kg": a.PCI,
                  "stamp": {"boundaries_sha256": a.SCHEDULES["quarter"], "solver_options": opts},
                  "schedule": {"knots": [{"time_s": 21600,
                      "conditions": {"regulation": {a.VALVE: {a.SETTING: 4825000}}}}]}}
        with self.assertRaises(ValueError):
            a.check_program(header, 150, strict=True)
        opts["relative_tolerance"] = 1e-12
        a.check_program(header, 150, strict=True)

    def test_refined_rejection_and_independent_balance(self):
        here = Path(__file__).parent
        report = json.loads((here / "quarter150.json").read_bytes())
        self.assertEqual(report["failures"], ["quarter / solver cumulative mass"])
        self.assertIsNone(report["economics"])
        self.assertNotIn("sensitivity", report)
        oracle = json.loads((here / "oracle150.json").read_bytes())
        for trial, row in oracle.items():
            self.assertEqual(row["journal_sha256"], report["runs"][trial]["journal_sha256"])
            self.assertAlmostEqual(row["independent_defect_kg"], row["cell_defect_kg"] + row["node_defect_kg"], places=18)
            self.assertAlmostEqual(row["inventory_change_kg"] - row["net_kg"], row["independent_defect_kg"], places=18)
            self.assertAlmostEqual(row["solver_kg"], row["sum_step_errors_kg"], places=18)
            self.assertEqual(abs(row["independent_defect_kg"]) > row["limit_kg"], trial == "quarter")

    def test_strict_replay_closes_balance_and_preserves_choice(self):
        here = Path(__file__).parent
        report = json.loads((here / "quarterstrict.json").read_bytes())
        oracle = json.loads((here / "oraclestrict.json").read_bytes())
        self.assertEqual(report["failures"], [])
        self.assertEqual(report["newton_tolerance"], 1e-12)
        self.assertEqual(report["economics"], a.economics(report["runs"], self.tariff, "quarter"))
        self.assertEqual(report["economics"]["decision"], "quarter")
        self.assertEqual(report["sensitivity"]["decision"], "hold")
        for trial, row in oracle.items():
            run = report["runs"][trial]
            self.assertEqual(row["journal_sha256"], run["journal_sha256"])
            self.assertEqual(run["steps"], 576)
            self.assertLessEqual(abs(row["independent_defect_kg"]), row["limit_kg"])
            self.assertEqual(run["opening_kg"], run["closing_kg"])
            self.assertLess(row["inventory_change_kg"], 0.)
            self.assertLess(abs(row["inventory_change_kg"]), 7.45e-9)
