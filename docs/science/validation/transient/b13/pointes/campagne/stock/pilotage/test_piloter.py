import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from test_stock import witness
from stock import DAY, SOURCES, TRIANGLE, evaluate, knots, mass_profiles, variant
from piloter import DAYS, programme, solve


class PilotageTest(unittest.TestCase):
    def test_solve_recovers_seven_causal_adjustments(self):
        gains = [100, 80, 60, 50, 37, 32, 23]
        expected = [0, 3, 5, 6, 6.5, 7, 7.5]
        residuals = [-sum(gains[d - i] * expected[i] for i in range(d + 1)) for d in range(DAYS)]
        self.assertEqual(solve(gains, residuals), expected)

    def test_program_keeps_service_at_all_knot_times(self):
        initial = variant(witness(), 24)
        plan = list(range(21, 28))
        request = programme(initial, plan, SOURCES, TRIANGLE, ceiling=900)["request"]
        self.assertEqual(request["duration_s"], DAYS * DAY)
        self.assertEqual(request["solver_options"]["step_control"],
                         {"adaptive": True, "relative_tolerance": .0001, "max_seconds": 900})
        profiles = mass_profiles(request)
        for day in range(DAYS):
            at = day * DAY
            for source in SOURCES:
                self.assertEqual(evaluate(knots(profiles[source]), at + 18 * 3600), 100 + plan[day])
                self.assertEqual(evaluate(knots(profiles[source]), at + DAY), 100)
            self.assertEqual(evaluate(knots(profiles["source_3"]), at + 18 * 3600), 100)
            self.assertEqual(evaluate(knots(profiles["sink"]), at + DAY / 2), -110)


if __name__ == "__main__":
    unittest.main()
