"""Checks of the scorer with no solver or external data."""
import json
import unittest

import score


class Checks(unittest.TestCase):
    def test_calendar_can_hide_an_extremum(self):
        for d in (-8., 8.):
            self.assertEqual(score.errors([0., 0.], [0., d, 0.], 2), (0., abs(d)))
            measured = score.peaks([0., 0.], [0., d, 0.])
            self.assertEqual(measured["shared"], (0., 0.))
            self.assertEqual(measured["interior"], (1/16, d))
            self.assertEqual(measured["excursion"], (1/16, d))

    def test_missed_threshold_and_rejected_forgery(self):
        a = {k: [0., 0.] for k in ("j", "sj.j", "kg")}
        b = {k: [0., 6., 0.] for k in a}
        r = {k: {name: {"time_s": t, "difference": d} for name, (t, d) in
                 score.peaks(a[k], b[k]).items()} for k in a}
        self.assertEqual(set(score.compare(a, b, r, a)["missed"]), set(a))
        r["kg"]["excursion"]["time_s"] = 0.
        with self.assertRaises(ValueError):
            score.compare(a, b, r, a)

    def test_nonlinear_trend_without_a_peak(self):
        values = score.peaks([0., 4.], [0., 3., 4.])
        self.assertEqual(values["interior"][1], 1.)
        self.assertEqual(values["excursion"][1], 0.)

    def test_exact_arrival_at_both_polarities_and_ambiguous_measurements(self):
        case, pipes, loads = list(score.cases())[-1]
        self.assertEqual(case, "loop")
        reference = score.reference(pipes, loads)
        self.assertIn("ja.a", reference)
        self.assertIn("ka.a", reference)
        self.assertNotIn("kb.b", reference)
        values = reference["sj.s"]
        for front in score.crossings(values, values, 1):
            self.assertEqual(front["status"], "pass")
            self.assertAlmostEqual(front["phase_s"], 0.)
            self.assertAlmostEqual(front["width_error_s"], 0.)
            self.assertEqual(front["misses"], 0)
        altered = values.copy()
        altered[3*score.HZ+1] = max(values)
        self.assertEqual(next(score.crossings(altered, values, 1))["status"], "unresolved")
        for front in score.crossings([0.]*len(values), values, 1):
            self.assertEqual(front["status"], "unresolved")

    def test_duplicate_or_missing_grid(self):
        row = "P80 " + json.dumps({"case": "loop", "grid": "A"})
        with self.assertRaisesRegex(ValueError, "duplicate"):
            score.read([row, row])
        with self.assertRaisesRegex(ValueError, "incomplete"):
            score.read([row])


if __name__ == "__main__":
    unittest.main()
