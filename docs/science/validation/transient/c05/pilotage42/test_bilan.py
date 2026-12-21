"""Contrôles du pilotage sans dépendance au corpus GasLib."""
from copy import deepcopy
import unittest
from math import fsum

from bilan import BASE, HERE, compare, read


class Pilotage(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.actions = read(HERE / "commandes.json")
        cls.day = read(HERE / "journee.json")

    def test_published_day(self):
        day = compare(self.day, self.actions)
        self.assertEqual(day, read(HERE / "resultats.json")["pilotage"])
        self.assertTrue(day["completed"])
        self.assertTrue(day["closer_to_initial_stock"])
        self.assertTrue(day["fewer_pressure_violations"])
        self.assertTrue(day["original_outside_pressure"])

    def test_original_limits_not_confused_with_study(self):
        step = deepcopy(self.day)
        step["steps"][0]["original_high_nodes"] = 39 + step["steps"][0]["high_nodes"]
        with self.assertRaisesRegex(ValueError, "origine"):
            compare(step, self.actions)

    def test_internal_sum_passes_but_totals_do_not(self):
        day = compare(self.day, self.actions)
        recomputed = fsum(s["step_balance_kg"] for s in self.day["steps"])
        self.assertAlmostEqual(recomputed, day["final_balance_kg"], delta=1.e-16)
        self.assertLessEqual(abs(recomputed), 1.e-7)
        self.assertGreater(abs(day["recomputed_final_balance_kg"]), 1.e-7)

    def test_terminal_correction_leaves_first_23_hours_untouched(self):
        before = read(HERE / "commandes-b.json")
        trials = read(HERE / "resultats.json")["b"]["shooting"]["trials"]
        before[-1]["delta_pa"] += trials[-1]["offset_pa"]
        self.assertEqual(self.actions, before)

    def test_initialization_refusal_does_not_pass(self):
        day = compare({"initializer_refusal": "test"}, self.actions)
        self.assertFalse(day["completed"])
        self.assertFalse(day["pressure_mass_and_coverage"])

    def test_unreported_pressure_violation_rejected(self):
        day = deepcopy(self.day)
        day["steps"][0].update(p_677_pa=5300001.1, high_nodes=0)
        with self.assertRaisesRegex(ValueError, "677"):
            compare(day, self.actions)

    def test_edited_action_rejected(self):
        actions = deepcopy(self.actions)
        actions[12]["delta_pa"] += 1.
        with self.assertRaisesRegex(ValueError, "commandes"):
            compare(self.day, actions)

    def test_missing_last_step_rejected(self):
        day = deepcopy(self.day)
        day["steps"].pop()
        with self.assertRaisesRegex(ValueError, "incohérents"):
            compare(day, self.actions)

    def test_mass_fail_and_pressure_fail_are_independent(self):
        for key, value in (("cumulative_balance_kg", -1.01e-7), ("high_pipes", 1)):
            day = deepcopy(self.day)
            day["steps"][-1][key] = value
            result = compare(day, self.actions)
            self.assertFalse(result["pressure_mass_and_coverage"])
            self.assertEqual(result["c05_mass_and_coverage"], key == "high_pipes")

    def test_balance_is_distinct_from_stock_return(self):
        reference = read(BASE / "resultats.json")["day"]
        self.assertTrue(reference["c05_mass_and_coverage"])
        self.assertGreater(reference["stock_change_kg"], 316000.)
        self.assertFalse(reference["pressure_mass_and_coverage"])


if __name__ == "__main__":
    unittest.main()
