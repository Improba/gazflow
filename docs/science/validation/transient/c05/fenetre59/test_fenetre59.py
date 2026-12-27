import json
import unittest

from indicateurs import HERE, differences, hourly, propagate
from relecture59 import check_windows, WINDOWS


class Windows(unittest.TestCase):
    def test_published_limits_and_failed_pilots(self):
        data = json.loads((HERE / "resultats.json").read_bytes())
        self.assertEqual(len(data["runs"]), 19)
        self.assertEqual(len(set(data["origins_by_width"].values())), 3)
        for key, trial in data["runs"].items():
            if key.startswith("classes"):
                self.assertIn("mole fractions sum", trial["refusal"])
                self.assertLess(trial["last_s"], 86400)
                continue
            self.assertEqual(trial["last_s"], 10800 if key.startswith("tranche") else 86400)
            self.assertLess(trial["max_balance_kg"], 1e-7)
            self.assertGreater(trial["accepted"], 0)
        for key, verdict in data["under_5_pa"].items():
            if key == "classes":
                self.assertIsNone(verdict)
                self.assertNotIn(key, data["hourly"])
                continue
            rows = data["hourly"][key]
            self.assertEqual([r["t_s"] for r in rows], list(range(3600, 86401, 3600)))
            self.assertIs(verdict, max(r["gap_pa"] for r in rows) < 5)
            self.assertIs(verdict, key in ("milieu", "fines"))
        self.assertGreater(data["width_effect"]["37.5/milieu/fines"]["gap_pa"], 10)

    def test_extend_towards_past_only(self):
        before = [[t, 9 if t == 5 else 0] for t in range(1, 7)]
        residuals = [dict(t_s=t, gap_pa=e) for t, e in enumerate([5, 7, 0, 8, 0, 2], 1)]
        widened = propagate(before, residuals, 2, 5)
        self.assertEqual([x[1] for x in widened], [7, 8, 8, 8, 9, 0])
        self.assertEqual(before[0], [1, 0])
        with self.assertRaises(ValueError):
            propagate(before, residuals[::-1], 2, 5)

    def test_compare_every_node(self):
        p = {str(i): 1. for i in range(4197)}
        day = {"steps": [{"t_s": 3600, "p": p}]}
        first = hourly(day, 1)
        second = {3600: dict(p, **{"3800": 8.})}
        self.assertEqual(differences(first, second), [{"t_s": 3600, "node": "3800", "gap_pa": 7.}])
        del second[3600]["0"]
        with self.assertRaises(ValueError):
            differences(first, second)
        with self.assertRaises(ValueError):
            hourly(day, 2)
        p["456"] = float("nan")
        with self.assertRaises(ValueError):
            hourly(day, 1)

    def test_reject_crossing_and_excess_after_entry(self):
        steps = [{"t_s": t} for t in range(3600, 86401, 3600)]
        day = {"steps": steps, "windows": [
            dict(start_s=a, end_s=b, max_seconds=3600) for a, b in WINDOWS]}
        check_windows(day, 7200, 3600)
        del steps[17]
        with self.assertRaises(ValueError):
            check_windows(day, 7200, 3600)
        steps.insert(17, {"t_s": 64800})
        del steps[16]
        with self.assertRaises(ValueError):
            check_windows(day, 7200, 3600)
