from dataclasses import replace
from datetime import datetime, timedelta, timezone
import unittest

from cli46 import common_scores, report_line
from interruption import HOUR, ZONE, ShadowModel, analogues, walk
from model import Emission, Forecast, Observation, Point

START = datetime(2021, 1, 4, tzinfo=timezone.utc)


def periodic(hours, missing=()):
    return [Observation(START + h * HOUR, START + (h + 2) * HOUR,
                        100 + (START + h * HOUR).astimezone(ZONE).hour)
            for h in hours if h not in missing]


class InterruptionTests(unittest.TestCase):
    def test_masked_periodic_series_and_late_receipts(self):
        first = 60 * 24 + 6
        last = first + 72
        hours = range(last + 14)
        issues = [START + h * HOUR for h in hours]
        data = periodic(hours, range(first, last))
        rows = [report_line(emission) for emission in walk(data, issues, 1)]
        self.assertEqual(rows[first]["secours46"], rows[first]["secours45"])
        self.assertEqual(rows[first + 3]["secours46"], rows[first + 3]["secours45"])
        for h in range(first + 4, last):
            point = rows[h]["secours46"]
            self.assertTrue(point["mode"].startswith("interruption_"))
            self.assertEqual(point["mwh"], 100 + issues[h].astimezone(ZONE).hour)
            self.assertLessEqual(point["basse_mwh"], point["mwh"])
            self.assertGreaterEqual(point["haute_mwh"], point["mwh"])
        self.assertEqual(rows[last + 2]["secours46"], rows[last + 2]["secours45"])
        cutoff_hour = first + 30
        cutoff = issues[cutoff_hour]
        visible = [row for row in data if row.received <= cutoff]
        self.assertLess(len(visible), len(data))
        changed = [replace(row, value=row.value * 5 + 500) if row.received > cutoff else row for row in data]
        for observations in (visible, changed):
            self.assertEqual(rows[:cutoff_hour + 1], [report_line(emission) for emission in
                             walk(observations, issues[:cutoff_hour + 1], 1)])

    def test_daily_schedule_respects_cadence(self):
        hours = range(40 * 24)
        rows = [replace(row, received=START + ((h // 24 + 2) * 24) * HOUR)
                for h, row in enumerate(periodic(hours))]
        issues = [START + h * HOUR for h in hours]
        forecast = [report_line(emission) for emission in walk(rows, issues, 24)]
        self.assertEqual([row["secours46"] for row in forecast], [row["secours45"] for row in forecast])

    def test_masked_slot_is_excluded_from_all_analogues(self):
        issue = START + 15 * timedelta(days=1)
        local = issue.astimezone(ZONE)
        days = range(1, 15)
        calendar = {(local.date() - timedelta(days=lag), local.hour):
                    Observation(issue - lag * 24 * HOUR, issue - (lag * 24 - 2) * HOUR, float(lag))
                    for lag in days}
        latest = calendar[local.date() - timedelta(days=8), local.hour]
        observed = {row.start: row for row in calendar.values()}
        proposed = analogues(issue, local, observed, calendar, latest)
        self.assertNotIn("semaine", proposed)
        self.assertEqual(proposed["persistance"].value, 8)
        self.assertTrue(all(point.latest_input <= latest.received for point in proposed.values()))

    def test_shadow_only_learns_targets_seen_after_exercise(self):
        model = ShadowModel()
        issue = START + 42 * 24 * HOUR
        local = issue.astimezone(ZONE)
        observed = {row.start: row for row in periodic(range(42 * 24)) if row.received <= issue}
        calendar = {(row.start.astimezone(ZONE).date(), row.start.astimezone(ZONE).hour): row
                    for row in observed.values()}
        model.exercise(issue, local, observed, calendar)
        age, proposals, _ = model.pending[issue]
        self.assertEqual(len(model.completed[age]), 0)
        model.receive(Observation(issue, issue + 2 * HOUR, 100))
        self.assertNotIn(issue, model.pending)
        self.assertEqual(len(model.completed[age]), 1)
        self.assertEqual(model.completed[age][0][2]["persistance"], abs(proposals["persistance"].value - 100))

    def test_intersection_drops_a_target_for_every_model(self):
        issue = START
        a = Forecast(Point(12.0, issue, "a"))
        b = Forecast(Point(16.0, issue, "b"))
        rows = [(issue.date(), 10, Emission(issue, None, {"a": a, "b": b}, {}, 0)),
                (issue.date(), 50, Emission(issue, None, {"a": a, "b": Forecast(None)}, {}, 0))]
        compared = common_scores(rows, ("a", "b"))
        self.assertEqual(compared["n"], 1)
        self.assertEqual(compared["scores"]["a"]["mae"], 2)
        self.assertEqual(compared["scores"]["b"]["mae"], 6)
