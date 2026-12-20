"""Synthetic diagnostics for the standalone candidate. No D03 selection or refit."""
from dataclasses import replace
from datetime import UTC, datetime, timedelta
import unittest

from evaluate import observations, result_metrics
from forecast import HOUR, Observation, Settings, walk_forward as references
from test_r12_periodic_fallback import ZONE, dataset
from variation import walk_forward


SETTINGS = Settings(
    history_days=56, minimum_same_hour_samples=6, recent_hour_samples=8,
    minimum_residual_samples=3, coverage_target=0.9, residual_window_days=60,
    minimum_completed_evaluations=48,
)
BASE = list(dataset(False))
START = datetime(2025, 1, 1, tzinfo=ZONE).astimezone(UTC)
ISSUES = [start for start, _, _ in BASE]
J = ISSUES.index(START)


def series(change, duration=24, scenario="main"):
    return observations([
        (start, end, value + change if START <= start < START + duration * HOUR else value)
        for start, end, value in BASE
    ], scenario)


def replay(rows, issues=ISSUES):
    return list(walk_forward(rows, issues, ZONE, SETTINGS))


def compare(rows):
    candidate = replay(rows)
    baseline = list(references(rows, ISSUES, ZONE, SETTINGS))
    output = {}
    for method in ("same_hour", "previous_week", "calendar_residual", "variation"):
        predictions = candidate if method == "variation" else [p[method] for p in baseline]
        scores = []
        for begin, end in [(J, J + 24), (J + 24, J + 48), (J + 48, len(ISSUES))]:
            scores.append(result_metrics([
                (predictions[i], rows[i].value) for i in range(begin, end)
                if predictions[i].estimate is not None
            ]))
        output[method] = scores
    return output


class VariationTests(unittest.TestCase):
    def test_missing_support_and_unscored_targets(self):
        empty = replay([], ISSUES[:12])
        self.assertEqual(len(empty), 12)
        self.assertTrue(all(p.estimate is None and p.low is None for p in empty))
        # History alone cannot calibrate forecasts that were never issued.
        p = replay(series(2)[:J], [START])[0]
        self.assertEqual(p.estimate.value, BASE[J][2])
        self.assertIsNone(p.last_calibration_receipt)
        self.assertIsNone(p.low)
        self.assertIsNone(p.high)

    def test_periodic_signal_is_unchanged(self):
        predictions = replay(series(0))
        for i in range(J, len(ISSUES)):
            p = predictions[i]
            self.assertEqual((p.issue, p.target), (ISSUES[i], ISSUES[i]))
            self.assertEqual((p.estimate.value, p.low, p.high), (BASE[i][2],) * 3)

    def test_signed_step_and_recovery(self):
        for change in (-2, 2):
            rows = series(change)
            predictions = replay(rows)
            for i in range(J, len(ISSUES)):
                # Two shifted readings suffice for a majority of the last three.
                expected = BASE[i][2] + (change if J + 3 <= i < J + 27 else 0)
                self.assertAlmostEqual(predictions[i].estimate.value, expected)
            stats = compare(rows)
            for method, expected in (("variation", (0.25, 0.25, 0)), ("same_hour", (2, 2, 0))):
                for score, count, mae in zip(stats[method], (24, 24, 120), expected, strict=True):
                    self.assertEqual((score["n"], score["interval_n"]), (count, count))
                    self.assertAlmostEqual(score["mae"], mae)

    def test_short_pulse_can_be_worse_than_the_calendar_method(self):
        scores = compare(series(2, 3))
        self.assertAlmostEqual(scores["variation"][0]["mae"], 0.5)
        self.assertGreater(scores["variation"][0]["mae"], scores["calendar_residual"][0]["mae"])

    def test_deferred_batch_does_not_trigger_a_stale_shift(self):
        rows = series(2, scenario="sensitivity")
        self.assertEqual(rows[J].received, START + 48 * HOUR)
        predictions = replay(reversed(rows))
        for i in range(J, len(rows)):
            self.assertEqual(predictions[i].estimate.value, BASE[i][2])
        self.assertAlmostEqual(predictions[J].estimate.value - rows[J].value, -2)

    def test_late_arrival_and_unseen_future(self):
        rows = series(-2)
        cutoff = START + 3 * HOUR
        rows[J] = replace(rows[J], received=cutoff + timedelta(minutes=1))
        issues = ISSUES[:J + 4]
        prefix = replay(rows, issues)
        self.assertEqual(prefix[-1].estimate.value, BASE[J + 3][2])
        self.assertEqual(prefix, replay([r for r in rows if r.received <= cutoff], issues))
        changed = [replace(r, value=r.value + 1000) if r.received > cutoff else r for r in rows]
        self.assertEqual(prefix, replay(reversed(changed), issues))
        for p in prefix:
            if p.estimate:
                self.assertLessEqual(p.estimate.latest_input, p.issue)
            if p.last_calibration_receipt:
                self.assertLessEqual(p.last_calibration_receipt, p.issue)

    def test_calibration_waits_for_receipt_and_uses_corrected_errors(self):
        rows = series(2)
        # Issue from J only, then inspect the short empirical window independently.
        settings = replace(SETTINGS, minimum_completed_evaluations=3, coverage_target=0.5)
        predictions = list(walk_forward(rows, ISSUES[J:J + 12], ZONE, settings))
        self.assertIsNone(predictions[3].low)
        for i in range(4, len(predictions)):
            p = predictions[i]
            errors = sorted(abs(predictions[k].estimate.value - rows[J + k].value)
                            for k in range(i - 1))
            self.assertAlmostEqual(p.high - p.estimate.value, errors[(i - 1) // 2])
            self.assertEqual(p.last_calibration_receipt, p.issue)
        self.assertEqual(predictions[-1].low, predictions[-1].high)

    def test_invalid_inputs(self):
        row = Observation(START, START + HOUR, 1)
        for rows in ([row, row], [replace(row, value=float("nan"))],
                     [replace(row, received=START)], [replace(row, value=-1)],
                     [replace(row, received=START.replace(tzinfo=None))]):
            with self.assertRaises(ValueError):
                replay(rows, [START])
        with self.assertRaises(ValueError):
            replay([], [START, START])


if __name__ == "__main__":
    unittest.main()
