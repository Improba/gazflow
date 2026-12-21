from dataclasses import replace
from datetime import datetime, timezone
from unittest import TestCase

from secours import HOUR, walk
from model import Observation
from repli import walk as repli42
from cli45 import report_line


class Chronologie(TestCase):
    origin = datetime(2021, 11, 1, tzinfo=timezone.utc)

    def series(self, weeks=4):
        slots = [self.origin + lag * HOUR for lag in range(weeks * 168)]
        return slots, [Observation(stamp, stamp + 2 * HOUR, 100 + stamp.hour) for stamp in slots]

    def test_exactitude_profil_et_perte(self):
        slots, rows = self.series()
        rows = [row for row in rows if row.start < slots[-72]]
        last = list(walk(rows, slots))[-1]
        point = last.predictions["robuste"].point
        self.assertEqual(point.value, 100 + slots[-1].hour)
        self.assertEqual(point.source, "analogue")
        self.assertLessEqual(point.latest_input, slots[-1])

    def test_abstention_au_dela_de_sept_jours(self):
        latest = Observation(self.origin, self.origin + 2 * HOUR, 40)
        boundary, after = list(walk([latest], (self.origin + 168 * HOUR, self.origin + 169 * HOUR)))
        self.assertEqual(boundary.predictions["robuste"].point.value, 40)
        self.assertIsNone(after.predictions["robuste"].point)

    def test_reception_future_et_repli_historique(self):
        slots, rows = self.series(2)
        cutoff = slots[-24]
        issues = [issue for issue in slots if issue <= cutoff]
        changed = [replace(row, value=10_000) if row.received > cutoff else row for row in rows]
        removed = [row for row in rows if row.received <= cutoff]
        original = list(walk(rows, issues))
        self.assertEqual([report_line(emission) for emission in original],
                         [report_line(emission) for emission in walk(changed, issues)])
        self.assertEqual([report_line(emission) for emission in original],
                         [report_line(emission) for emission in walk(removed, issues)])
        self.assertEqual([emission.predictions["repli42"] for emission in original],
                         [emission.predictions["robuste"] for emission in repli42(rows, issues)])

    def test_reception_inclusive_sur_valeurs_desordonnees(self):
        issue = self.origin + 3 * HOUR
        older = Observation(self.origin, issue, 20)
        latest = Observation(self.origin + HOUR, issue, 30)
        result = next(walk([latest, older], (issue,)))
        self.assertEqual(result.latest_observed, latest.start)
        self.assertEqual(result.predictions["robuste"].point.value, 30)
        self.assertEqual(result.predictions["robuste"].point.latest_input, issue)
