"""Contrôles du rapport conservé, sans exécuter le réseau complet en CI."""
from unittest import TestCase
from threads import HERE, PILOT, read, summary


class ThreadChecks(TestCase):
    def setUp(self):
        self.data = read(HERE / "threads.json")
        self.runs = self.data["runs"]

    def test_scientific_trace(self):
        target = read(PILOT / "stocks.json")
        for row in self.runs:
            self.assertEqual(row["normalized_sha256"], target["normalized_sha256"])
            self.assertEqual(row["observed_steps"], 325)
            self.assertEqual(row["last_s"], 86400)
            self.assertEqual(row["steps_outside_pressure"], 0)
            self.assertEqual(row["original_high_nodes"], [38, 38])
            self.assertEqual(row["original_below_minimum_1"], 325)
            for field, key in [("recomputed_max_balance_kg", "max_abs_kg"),
                               ("recomputed_final_balance_kg", "final_kg"),
                               ("stock_change_kg", "final_change_kg")]:
                self.assertEqual(row[field], target["corrected"][key])
            self.assertLessEqual(row["recomputed_max_balance_kg"], 1e-7)

    def test_crossed_order(self):
        self.assertEqual(summary(self.runs), self.data["summary"])
        for runs in [self.runs[:-1], self.runs[1:] + self.runs[:1]]:
            with self.assertRaises(ValueError):
                summary(runs)

    def test_invalid_measurement(self):
        for key, invalid in [("cpu_s", float("nan")), ("day_s", -1),
                             ("observed_peak_tasks", 1), ("wall_s", 0.1)]:
            with self.assertRaises(ValueError):
                summary([{**self.runs[0], key: invalid}, *self.runs[1:]])

    def test_strict_wall_target(self):
        for row in self.runs:
            row.update(wall_s=299.99, stationary_s=1, day_s=200)
        self.runs[0]["wall_s"] = 300
        self.assertFalse(summary(self.runs)["2"]["all_under_300_s"])
        self.assertTrue(summary(self.runs)["4"]["all_under_300_s"])
