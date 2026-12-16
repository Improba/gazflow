import csv
from dataclasses import replace
from datetime import UTC, date, datetime, timedelta
from io import StringIO
import unittest
from zoneinfo import ZoneInfo

from evaluate import evaluate_series, row_slots
from forecast import HOUR, METHODS, Observation, Settings, walk_forward

UTC_ZONE = ZoneInfo("UTC")
PARIS = ZoneInfo("Europe/Paris")
START = datetime(2023, 12, 1, tzinfo=UTC)
SETTINGS = Settings(
    history_days=56, minimum_same_hour_samples=6, recent_hour_samples=8,
    minimum_residual_samples=3, coverage_target=0.9, residual_window_days=60,
    minimum_completed_evaluations=48,
)


def sample(hours):
    return [Observation(START + i * HOUR, START + (i + 2) * HOUR, float(i % 24)) for i in range(hours)]


def schedule(hours):
    return (START + i * HOUR for i in range(hours))


class ForecastTests(unittest.TestCase):
    def test_exact_daily_and_weekly_persistence_on_independent_periodic_load(self):
        data = sample(24 * 42)
        predictions = list(walk_forward(data, schedule(len(data)), UTC_ZONE, SETTINGS))
        for index in range(24 * 21, len(data)):
            point = predictions[index]
            self.assertEqual(point["same_hour"].estimate.value, data[index].value)
            self.assertEqual(point["previous_week"].estimate.value, data[index].value)
            self.assertEqual(point["calendar_residual"].estimate.value, data[index].value)
            self.assertEqual(point["same_hour"].low, data[index].value)
        anchor = 24 * 35 + 5
        self.assertEqual(predictions[anchor]["persistence"].estimate.value, data[anchor - 2].value)
        self.assertNotEqual(predictions[anchor]["persistence"].estimate.value, data[anchor].value)

    def test_future_and_unreceived_values_do_not_change_as_of_predictions(self):
        data = sample(24 * 45)
        boundary = START + 24 * 40 * HOUR
        tampered = [replace(row, value=row.value + 100_000) if row.received > boundary else row for row in data]
        before = list(walk_forward(data, schedule(24 * 40 + 1), UTC_ZONE, SETTINGS))
        after = list(walk_forward(tampered, schedule(24 * 40 + 1), UTC_ZONE, SETTINGS))
        self.assertEqual(before, after)
        for period in before:
            for pred in period.values():
                if pred.estimate:
                    self.assertLessEqual(pred.estimate.latest_input, pred.issue)
                if pred.last_calibration_receipt:
                    self.assertLessEqual(pred.last_calibration_receipt, pred.issue)

    def test_late_arrival_not_used_early_and_missing_reference_abstains(self):
        data = sample(72)
        data[39] = replace(data[39], received=START + 66 * HOUR, value=555)
        predictions = list(walk_forward(data, schedule(72), UTC_ZONE, SETTINGS))
        self.assertIsNone(predictions[63]["same_hour"].estimate)
        self.assertEqual(predictions[40]["persistence"].estimate.value, data[38].value)
        self.assertIsNone(predictions[63]["previous_week"].estimate)
        # A late historical reading arriving right on the support boundary is admitted.
        origins = [START + i * HOUR for i in range(72)]
        data[40] = replace(data[40], received=START + 64 * HOUR, value=666)
        exact = list(walk_forward(data, origins, UTC_ZONE, SETTINGS))[64]["same_hour"].estimate
        self.assertEqual((exact.value, exact.latest_input), (666, origins[64]))

    def test_rejects_leaked_and_invalid_observations(self):
        row = sample(1)[0]
        for rows, reason in [
            ([replace(row, received=row.start)], "antérieure"),
            ([replace(row, value=-1)], "consommation"),
            ([replace(row, value=float("nan"))], "consommation"),
            ([row, replace(row, value=9)], "dupliqué"),
            ([replace(row, received=row.received.replace(tzinfo=None))], "fuseau"),
        ]:
            with self.subTest(reason=reason):
                with self.assertRaisesRegex(ValueError, reason):
                    list(walk_forward(rows, schedule(3), UTC_ZONE, SETTINGS))
        with self.assertRaisesRegex(ValueError, "strictement croissantes"):
            list(walk_forward([row], [START, START], UTC_ZONE, SETTINGS))

    def test_dst_gas_day_uses_its_true_civil_boundary(self):
        self.assertIsNone(row_slots(date(2024, 3, 30), 6, PARIS))
        self.assertIsNone(row_slots(date(2025, 10, 25), 6, PARIS))
        self.assertIsNone(row_slots(date(2025, 10, 26), 0, PARIS))
        starts, end = row_slots(date(2025, 10, 26), 6, PARIS)
        self.assertEqual((len(starts), end - starts[0], starts[18].astimezone(PARIS).hour), (24, timedelta(days=1), 0))
        self.assertEqual(starts[18].astimezone(PARIS).date(), date(2025, 10, 27))

    def test_selection_is_immune_to_holdout_and_common_samples_are_explicit(self):
        plan = {
            "data_start": "2023-12-01", "selection": ["2024-01-01", "2024-01-08"],
            "holdout": ["2024-01-08", "2024-01-15"], "forecast_horizon_hours": 1,
            "methods": list(METHODS), "atypical_holdout_days": ["2024-01-10"],
            "calendar_residual": {"history_days": 56, "minimum_same_hour_samples": 6,
                                  "recent_hour_samples": 8, "minimum_residual_samples": 3},
            "intervals": {"coverage_target": 0.9, "residual_window_days": 60,
                          "minimum_completed_evaluations": 48},
        }
        data = sample(24 * 45)
        base = [(row.start, row.start + timedelta(days=1), row.value) for row in data]
        cutoff = datetime(2024, 1, 8, tzinfo=UTC)
        changed = [(start, end, value + (100_000 if start >= cutoff else 0)) for start, end, value in base]
        first = evaluate_series("test", base, plan, UTC_ZONE, "main", csv.writer(StringIO()))
        second = evaluate_series("test", changed, plan, UTC_ZONE, "main", csv.writer(StringIO()))
        self.assertEqual(first["selection_choice"], second["selection_choice"])
        self.assertEqual(first["metrics"]["selection"], second["metrics"]["selection"])
        self.assertEqual(first["peak_threshold_mwh"], second["peak_threshold_mwh"])
        self.assertNotEqual(first["metrics"]["holdout"], second["metrics"]["holdout"])
        self.assertEqual(first["metrics"]["holdout_atypical"]["counts"]["paired"], 24)
        self.assertEqual({row["n"] for row in first["metrics"]["holdout"]["paired"].values()}, {168})
        sensitive = evaluate_series("test", base, plan, UTC_ZONE, "sensitivity", csv.writer(StringIO()))
        self.assertIsNone(sensitive["selection_choice"])
        self.assertEqual(sensitive["metrics"]["holdout"]["by_method"]["same_hour"]["n"], 0)
        self.assertGreater(sensitive["metrics"]["holdout"]["by_method"]["previous_week"]["n"], 0)


if __name__ == "__main__":
    unittest.main()
