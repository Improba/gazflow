from dataclasses import replace
from datetime import UTC, datetime, timedelta
import unittest
from zoneinfo import ZoneInfo

from export_c10 import fixed_slots, node_forecasts
from forecast import HOUR, Observation, Settings


class C10ExportTests(unittest.TestCase):
    def setUp(self):
        self.paris = ZoneInfo("Europe/Paris")
        self.settings = Settings(56, 6, 8, 3, 0.9, 60, 48)
        self.issue = datetime(2025, 10, 25, 4, tzinfo=UTC)
        self.end = self.issue + 49 * HOUR
        begin = self.issue - timedelta(days=30)
        self.rows = [
            Observation(begin + offset * HOUR, begin + (offset + 2) * HOUR, float(offset % 24))
            for offset in range(24 * 31)
        ]

    def test_freezes_all_49_targets_at_one_issue_without_future_observations(self):
        changed = [
            replace(row, value=100_000.0) if row.received > self.issue else row
            for row in self.rows
        ]
        def export(rows):
            return fixed_slots(rows, self.issue, self.issue, self.end, self.paris, self.settings, "persistence")
        slots = export(self.rows)
        self.assertEqual(slots, export(changed))
        self.assertEqual(len(slots), 49)
        self.assertEqual(slots[0]["start_utc"], "2025-10-25T04:00:00Z")
        self.assertEqual(slots[-1]["start_utc"], "2025-10-27T04:00:00Z")
        self.assertEqual({slot["last_input_receipt_utc"] for slot in slots}, {"2025-10-25T04:00:00Z"})
        self.assertEqual({slot["prediction_mwh_pcs_0c"] for slot in slots}, {22.0})

    def test_refuses_missing_method_or_double_counted_series(self):
        with self.assertRaisesRegex(ValueError, "indisponible"):
            fixed_slots(self.rows, self.issue, self.issue, self.end, self.paris, self.settings, "same_hour")
        mappings = [("a", "idf", "persistence", ".6", "55"), ("b", "idf", "persistence", ".6", "55")]
        with self.assertRaisesRegex(ValueError, "dépassent 100 %"):
            node_forecasts(mappings, {"idf": self.rows}, self.issue, self.issue, self.end, self.paris, self.settings)


if __name__ == "__main__":
    unittest.main()
