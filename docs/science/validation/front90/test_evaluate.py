"""Regression tests for crossing ambiguity, integration and trial accounting."""
from pathlib import Path
import unittest
from evaluate import forecast, compare, evaluate, metrics, spread


class FrontTests(unittest.TestCase):
    def test_published_campaign_keeps_failed_checks_and_all_comparisons(self):
        report = evaluate(Path(__file__).with_name("trace.log.gz"))
        self.assertEqual(len(report["comparisons"]), 17)
        self.assertEqual(report["comparisons"]["A/full"]["above"], [4, 0, 10, 0])
        self.assertEqual(report["comparisons"]["AB/full"]["above"], [0, 0, 14, 0])
        self.assertEqual(report["comparisons"]["BC/split"]["width_s"], [14, 0, 0, 0])
        completed = [r for r in report["trials"] if r["grid"] != "D"]
        self.assertEqual(len(completed), 84)
        self.assertFalse(any(r["passed"] for r in completed))
        self.assertEqual([(r["grid"], r["policy"], r["n"]) for r in completed if not r["solver"]],
                         [("reserved", "production", 60), ("reserved", "production", 120)])
        ambiguous = [r["q"] for r in completed if r["q"]["unresolved"]]
        self.assertEqual(len(ambiguous), 1)
        self.assertIn("delay_s", ambiguous[0])
        self.assertNotIn("width_s", ambiguous[0])

    def test_exact_linear_transition(self):
        report = metrics([(0., 0.), (0.25, 0.), (0.375, 1.), (1., 1.)], 0.3125)
        self.assertAlmostEqual(report["diffusion_s"], 0.125/6)
        self.assertAlmostEqual(report["width_s"], 0.1)
        self.assertEqual(report["delay_s"], 0.)
        self.assertEqual(report["misses"], 0)
        self.assertTrue(report["pass"])

    def test_saturated_integral(self):
        self.assertAlmostEqual(spread(-1., 2.), 1/18)
        self.assertAlmostEqual(spread(2., -1.), 1/18)
        self.assertEqual(spread(0.5, 0.5), 0.25)
        self.assertEqual(spread(-1., -1.), 0.)
        self.assertEqual(spread(1., 2.), 0.)

    def test_multiple_or_missing_crossings(self):
        observed = metrics([(0., -0.5), (1., 0.6), (2., 0.2), (3., 0.5)], 1.5)
        self.assertEqual(observed["unresolved"], 2)
        self.assertEqual(observed["misses"], 1)
        self.assertEqual(len(observed["brackets"][1]), 3)
        self.assertEqual(observed["below"], 0.5)
        self.assertNotIn("delay_s", observed)
        self.assertFalse(observed["pass"])

    def test_plateau_is_not_an_instant(self):
        plateau = metrics([(0., 0.), (1., 0.5), (2., 0.5), (3., 1.)], 1.5)
        self.assertEqual(plateau["unresolved"], 1)
        self.assertEqual(plateau["brackets"][1][1], [1., 2., None, False])

    def test_forecast_does_not_depend_on_storage_orientation(self):
        step, zero = [2., 0., 0.], [0.] * 3
        self.assertGreater(forecast((step, zero), 2., 1000.), 0.05)
        self.assertGreater(forecast((zero, step), 2., -1000.), 0.05)
        self.assertEqual(forecast((step, zero), 2., 1.), 0.)

    def test_compare_counts_unresolved_and_absolute_delay(self):
        control = {"p": {"delay_s": 1.}, "q": {"delay_s": 2.}}
        trial = {"p": {"delay_s": -1.5}, "q": {"delay_s": -1.5}}
        self.assertEqual(compare([(control, trial), (control, {})])["delay_s"], [1, 0, 1, 2])


if __name__ == "__main__":
    unittest.main()
