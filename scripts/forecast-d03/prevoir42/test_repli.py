from dataclasses import replace
from datetime import datetime, UTC
import unittest

from model import Emission, Forecast, HOUR, Observation, Point
from repli import Selector, report_line, walk

START = datetime(2022, 11, 1, tzinfo=UTC)


def sample(issue, latest):
    predictions = {name: Forecast(Point(value, latest + HOUR, name))
                   for name, value in (("persistance", 100), ("veille", 30), ("semaine", 70))}
    return Emission(issue, latest, predictions, {}, 0)


class SelectionTests(unittest.TestCase):
    def test_selects_best_expert_only_after_shared_error_support(self):
        model = Selector()
        for h in range(48):
            issue = START + h * HOUR
            self.assertEqual(model.forecast(sample(issue, issue - 2 * HOUR)).point.source, "persistance")
            model.receive(Observation(issue, issue + HOUR, 30))
        reserve = START + 48 * HOUR
        result = model.forecast(sample(reserve, reserve - 2 * HOUR))
        self.assertEqual(result.point.source, "veille")
        self.assertEqual(result.point.value, 30)
        self.assertEqual(result.calibration_received, reserve)
        self.assertEqual(result.point.latest_input, reserve)

    def test_unavailable_expert_cannot_win_with_fewer_pairs(self):
        model = Selector()
        for h in range(48):
            issue = START + h * HOUR
            emission = sample(issue, issue - 2 * HOUR)
            pred = {**emission.predictions, "veille": Forecast(None)}
            model.forecast(replace(emission, predictions=pred))
            model.receive(Observation(issue, issue + HOUR, 70))
        reserve = START + 48 * HOUR
        result = model.forecast(sample(reserve, reserve - 2 * HOUR))
        self.assertEqual(result.point.source, "persistance")
        self.assertEqual(result.point.value, 100)

    def test_stale_persistence_falls_back_to_available_calendar(self):
        policy = Selector()
        result = policy.forecast(sample(START, START - 49 * HOUR))
        self.assertEqual(result.point.source, "veille")
        self.assertIsNone(policy.forecast(sample(START + HOUR, START - 168 * HOUR)).point)

    def test_perturbation_before_receipt_leaves_choices_and_intervals_identical(self):
        stamps = [START + offset * HOUR for offset in range(12 * 24)]
        cutoff = stamps[10 * 24]
        issues = stamps[:10 * 24 + 1]
        source = [Observation(stamp, stamp + 2 * HOUR, stamp.hour ** 2 + 20) for stamp in stamps]
        modified = [row if row.received <= cutoff else replace(row, value=50_000) for row in source]
        normal = [report_line(emission) for emission in walk(source, issues)]
        self.assertEqual(normal, [report_line(emission) for emission in walk(modified, issues)])
        self.assertIsNotNone(normal[-1]["repli"]["reception_calage_utc"])


if __name__ == "__main__":
    unittest.main()
