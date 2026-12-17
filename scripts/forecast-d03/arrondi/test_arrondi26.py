"""Contrôles de l’arrondi de l’échelle sur des mesures synthétiques."""
from datetime import date, timedelta
from fractions import Fraction
from math import inf, nextafter
import unittest

import audit26_arrondi as audit


class Arrondi(unittest.TestCase):
    def test_quartiles_to_exact_weighted_sum(self):
        # Douze jours sans changement d’heure. La persistance voit le point à h-2.
        start = date(2025, 1, 1)
        origin = audit.midnight(start)
        targets = [((31*i*i + 37*i + 19) % 521) / 7 for i in range(12*24)]
        rows = [(origin + i * audit.HOUR, origin + (1 + i//24) * audit.DAY, value)
                for i, value in enumerate(targets)]
        outputs = audit.reference(rows, "persistence", "main", start + timedelta(days=9),
                                  start + timedelta(days=12), start)
        errors = {i: abs(targets[i] - targets[i-2]) for i in range(2, len(targets))}
        differences = 0

        def q75(group):
            self.assertGreaterEqual(len(group), 48)
            return sorted(group)[(3 * len(group) - 1) // 4]

        for t, row in zip(range(9*24, 12*24), outputs, strict=True):
            hours = range(2, t-1)
            whole = q75([errors[i] for i in hours])
            recent = q75([errors[i] for i in hours if i >= t-168])
            sector = q75([errors[i] for i in hours if i % 24 // 6 == t % 24 // 6])
            exact = (Fraction(whole) + 2 * Fraction(recent) + Fraction(sector)) / 4
            differences += float(exact) != (whole + 2 * recent + sector) / 4
            self.assertEqual(row["scale_mwh"], float(exact), row["issue_utc"])
        self.assertGreater(differences, 0, "cas non discriminant")

    def test_one_ulp_perturbation_is_not_tolerated(self):
        expected = dict.fromkeys(audit.FIELDS)
        expected.update(series="synthétique", issue_utc="2025-01-11T00:00:00+00:00", scale_mwh=100.)
        row = {k: "" if v is None else str(v) for k, v in expected.items()}
        audit.check_row(row, expected)
        for direction in (inf, -inf):
            changed = dict(row, scale_mwh=str(nextafter(expected["scale_mwh"], direction)))
            with self.assertRaisesRegex(ValueError, "scale_mwh"):
                audit.check_row(changed, expected)
