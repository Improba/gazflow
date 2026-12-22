"""Contrôles rapides sans trajectoires ni données GasLib."""
from copy import deepcopy
import json
from math import nan
import unittest

from verifier import (BALANCE, CUT, GRIDS, HERE, HISTORY, calendar, compare_service,
                      hydraulic, original_knots, ref, score)


class CalendarTests(unittest.TestCase):
    def test_locked_horizon_and_morning_tariff(self):
        for dt, width in GRIDS.items():
            stops, ends = calendar(dt)
            self.assertEqual(ends[-1], CUT*2)
            self.assertEqual(ends[:72], list(range(CUT+150, CUT+10801, 150)))
            self.assertEqual(len(ends), len(set(ends)))
            self.assertTrue(all(b-a in (dt, 150) for a, b in zip([CUT]+ends, ends)))
            self.assertTrue(set(i*3600 for i in range(25, 49)).issubset(ends))
            self.assertTrue(all(t+CUT in ends for t in stops))
            self.assertIn(40800 if width == 300 else 40950, stops)

    def test_missing_stop_and_altered_ramp(self):
        def knot(t, q):
            return dict(time_s=t, conditions=dict(source=q, id="a"), transition="linear")

        knots = [knot(0, 1.), knot(300, 2.), knot(600, 3.)]
        self.assertEqual(original_knots(knots, {300}, [0, 600]), knots[::2])
        with self.assertRaises(ValueError):
            original_knots(knots[::2], {300}, [0, 600])
        knots[1]["conditions"]["source"] += 1.e-9
        with self.assertRaises(ValueError):
            original_knots(knots, {300}, [0, 600])

    def test_masses_cannot_hide_a_shortfall(self):
        _, ends = calendar(100)
        one = {k: [2.] * len(ends) for k in ("a", "b")}
        self.assertEqual(compare_service(ends, one, one)["max_day_kg"], 0.)
        # Opposite differences by customer and step cancel over the first hour.
        two = deepcopy(one)
        for k, sign in zip(one, (1., -1.)):
            two[k][0] += 2e-8 * sign
            two[k][1] -= 2e-8 * sign
        with self.assertRaisesRegex(ValueError, "débit"):
            compare_service(ends, one, two)
        # Each step now passes. Opposite hourly discrepancies still cancel over the day.
        two = deepcopy(one)
        for i in range(48):
            two["a"][i] += 1e-9 if i < 24 else -1e-9
        with self.assertRaisesRegex(ValueError, "horaire"):
            compare_service(ends, one, two)
        two["a"][0] = nan
        with self.assertRaises(ValueError):
            compare_service(ends, one, two)
        with self.assertRaises(ValueError):
            compare_service(ends[:-1], one, one)

    def test_energy_deficit_and_unaccounted_purchase(self):
        a, b = deepcopy(list(HISTORY["actual"]["full"].values()))
        b["closing_mwh_pcs"] = a["opening_mwh_pcs"] - 0.1
        with self.assertRaises(ValueError):
            ref.check_stock(a, b)
        a, b = deepcopy(list(HISTORY["actual"]["day2"].values()))
        a["supply_kg"] += 1.
        with self.assertRaises(ValueError):
            score(a, b, HISTORY["forecast_choice"]["rankings"][0])

    def test_only_balance_columns_leave_the_prefix(self):
        row = dict(time_s=86550., p={"a": 5e6}, q={"b": 1.}, **dict.fromkeys(BALANCE, 1e-9))
        self.assertEqual(hydraulic(row), hydraulic(row | dict.fromkeys(BALANCE, 2e-9)))
        self.assertNotEqual(hydraulic(row), hydraulic(row | {"q": {"b": 1. + 1e-15}}))
        for key in BALANCE:
            with self.assertRaisesRegex(ValueError, "colonnes"):
                hydraulic({k: v for k, v in row.items() if k != key})

    def test_published_refusal_matches_the_unchanged_limit(self):
        report = json.loads((HERE / "controle.json").read_text())
        fields = ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg")
        self.assertEqual(report["mass_limit_kg"], 1e-7)
        for grid in report["grids_s"].values():
            expected = [f"{plan}/J2/{field}" for plan in ("hold", "quarter") for field in fields
                        if abs(grid["day2"][plan][field]) > report["mass_limit_kg"]]
            self.assertTrue(expected)
            self.assertEqual(grid["failures"], expected)
            self.assertFalse(grid["validated"])
            self.assertIsNone(grid["scoring"])


if __name__ == "__main__":
    unittest.main()
