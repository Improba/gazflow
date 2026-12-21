from datetime import datetime, timedelta
import unittest

from recalage import Adaptation, HOUR, ZONE, recenter, walk
from model import Forecast, Observation, Point


class RecalageTest(unittest.TestCase):
    def setUp(self):
        self.issue = datetime.fromisoformat("2023-02-13T10:00:00+00:00")
        self.latest = Observation(self.issue - 76 * HOUR, self.issue - 74 * HOUR, 150)
        self.observed = {}
        self.calendar = {}
        for hour in range(24):
            stamp = self.latest.start - hour * HOUR
            self.observed[stamp] = Observation(stamp, stamp + 2 * HOUR, 150 if hour else 1000)
        for days in (7, 14, 21):
            lag = timedelta(days=days)
            donor = Observation(self.issue - lag, self.issue - lag + 2 * HOUR, 300)
            local = donor.start.astimezone(ZONE)
            self.calendar[local.date(), local.hour] = donor
            for stamp in tuple(self.observed):
                if stamp > self.latest.start - 24 * HOUR:
                    previous = stamp - lag
                    self.observed[previous] = Observation(previous, previous + 2 * HOUR, 100)

    def test_decayed_recentring_and_receipts(self):
        point = recenter(self.issue, self.latest, self.observed, self.calendar)
        self.assertEqual(point, Point(325, self.latest.received, "recalage_24h"))

    def test_no_recent_pairs_or_no_donors(self):
        self.assertIsNone(recenter(self.issue, self.latest, {}, self.calendar))
        self.assertIsNone(recenter(self.issue, self.latest, self.observed, {}))

    def test_passthrough_without_degradation(self):
        model = Adaptation()
        model.receive(Observation(self.issue - 4 * HOUR, self.issue - 2 * HOUR, 10))
        previous = Forecast(Point(50, self.issue - 2 * HOUR, "previous"))
        self.assertIs(model.forecast(self.issue, previous), previous)

    def test_walk_mutates_unreceived_measurements_and_abstains_after_seven_days(self):
        rows = [self.latest, Observation(self.issue - 72 * HOUR, self.issue + HOUR, 600)]
        first = next(walk(rows, [self.issue], 1))
        removed = next(walk(rows[:1], [self.issue], 1))
        self.assertEqual(first.predictions, removed.predictions)
        endpoint = self.issue + 168 * HOUR
        self.assertIsNone(next(walk(rows, [endpoint], 1)).predictions["robuste"].point)


if __name__ == "__main__":
    unittest.main()
