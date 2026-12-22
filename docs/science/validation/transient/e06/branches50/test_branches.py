"""Contrôles rapides sans compilateur, accès réseau ou dépendance externe."""
import math
import os
import unittest
from pathlib import Path

import comparer as c


class Branches(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.base = c.read(c.HERE / "trace.csv")
        cls.rows = c.read(os.environ["REJEU_E06"]) if os.getenv("REJEU_E06") else cls.base
        cls.samples = list(c.compare(cls.rows))

    def test_axes(self):
        for frame, (xl, xr, yl, yr, hl, hr) in c.AXES.items():
            self.assertEqual(c.seconds(frame, xl, yl), 0)
            self.assertEqual(c.seconds(frame, xr, hr), 10)
            self.assertAlmostEqual(c.seconds(frame, (xl+xr)/2, (yl+yr+hl+hr)/4), 5)
            with self.assertRaises(ValueError):
                c.seconds(frame, xr+1, 0)
        obs = c.observations()
        self.assertAlmostEqual(obs[0.07, 5.5, 6], 9.32, delta=0.02)
        self.assertAlmostEqual(obs[0.4, 0, 3], 1.14, delta=0.02)
        self.assertEqual(c.verdict(0.1, -1), "absent")

    def test_grilles(self):
        self.assertEqual(len(self.rows), 36)
        self.assertEqual(len(self.samples), 24)
        for n, y, s, ref, (a, b, d) in self.samples:
            with self.subTest(N=n, Y=y, prise=s):
                self.assertGreater(min(a, b, d), 0)
                self.assertLessEqual(abs(b-d), 0.05)
                self.assertEqual(c.verdict(ref, b), c.verdict(ref, d))

    def test_decharge_et_propagation(self):
        for (n, y, _), row in self.rows.items():
            with self.subTest(N=n, Y=y):
                self.assertEqual(row["sonique_s"] == row["t_s"], n <= 0.24)
                times = [row[f"t{i}_s"] for i in range(3, 7)]
                for left, right in zip(times, times[1:]):
                    self.assertLess(left, right)
                # Sur ce témoin, le passage ne précède pas le front idéal.
                self.assertGreater(times[-1], (432.1 + y) / math.sqrt(1.4*287*288))

    def test_verdict_et_sensibilite(self):
        early = [(n, y, s) for n, y, s, ref, t in self.samples
                 if c.verdict(ref, t[-1]) == "tôt"]
        self.assertEqual(len(early), 11)
        self.assertEqual(sum(s == 6 for _, _, s in early), 4)
        self.assertEqual(sum(n == 0.07 for n, _, _ in early), 9)
        self.assertEqual(sum(c.verdict(r, t[-1]) == "dans la plage"
                             for _, _, _, r, t in self.samples), 13)
        changed = set()
        for offset in (-1, 1):
            moved = c.observations(offset)
            for n, y, s, ref, times in self.samples:
                if c.verdict(ref, times[-1]) != c.verdict(moved[n, y, s], times[-1]):
                    changed.add((n, y, s))
        self.assertEqual(changed, {(1, 1.5, 6), (0.4, 5.5, 5)})

    def test_retards_et_rejeu(self):
        obs = c.observations()
        for n in c.OPENINGS:
            expected = obs[n, 5.5, 6] - obs[n, 0, 6]
            actual = self.rows[n, 5.5, 880]["t6_s"] - self.rows[n, 0, 880]["t6_s"]
            self.assertGreater(expected, 2*c.BAND)
            self.assertAlmostEqual(expected, actual, delta=2*c.BAND)
        if not os.getenv("REJEU_E06"):
            return
        for key, row in self.rows.items():
            for field, value in row.items():
                with self.subTest(cas=key, colonne=field):
                    self.assertTrue(math.isclose(value, self.base[key][field],
                                                 rel_tol=1e-8, abs_tol=1e-10))

    def test_lectures_incompletes_et_bilans(self):
        rows = list(self.rows.values())
        with self.assertRaises(ValueError):
            c.validate(rows[:-1])
        with self.assertRaises(ValueError):
            c.validate(rows + [rows[0]])
        for key, value in (("t6_s", math.nan), ("CFL", 0.51), ("sonique_s", 50),
                           ("t4_s", 13), ("m_kg", 1.4), ("rejet_J", 100),
                           ("defaut_E_bras", 1e-6), ("defaut_m_bras", 1e-6)):
            with self.subTest(colonne=key), self.assertRaises(ValueError):
                c.validate([*rows[:-1], {**rows[-1], key: value}])

    def test_echange_et_bilans(self):
        for h in (25, 100):
            name = f"paroi-{h}.csv"
            original = c.read(c.HERE / name, h)
            path = Path(os.getenv("REJEU_PAROI", c.HERE)) / name
            variant = c.read(path, h)
            with self.assertRaises(ValueError):
                c.read(path, 125-h)
            wrong = list(variant.values())
            wrong[0] = {**wrong[0], "chaleur_J": 0}
            with self.assertRaisesRegex(ValueError, "bilan"):
                c.validate(wrong, h)
            for key, row in variant.items():
                self.assertGreater(row["chaleur_J"], 0)
                for field, value in row.items():
                    self.assertTrue(math.isclose(value, original[key][field],
                                                 rel_tol=1e-8, abs_tol=1e-10))
            for n, y, s, ref, times in c.compare(variant):
                with self.subTest(h=h, N=n, Y=y, prise=s):
                    self.assertGreater(min(times), 0)
                    self.assertGreater(times[-1], ref)
                    if n == 0.07:
                        self.assertEqual(c.verdict(ref, times[-1]), "tard")
                    else:
                        old = self.base[n, y, 880][f"t{s}_s"]
                        self.assertGreater(times[-1]-ref, abs(old-ref))
            summary = list(c.sensitivity(self.base, variant))
            self.assertEqual(sum(r[3] for r in summary), 5 if h == 25 else 1)
            self.assertEqual(sum(r[4] for r in summary), 1 if h == 25 else 0)
            self.assertGreater(max(r[7] for r in summary), 0.05)
            self.assertEqual(sum(r[8] for r in summary), 0)


if __name__ == "__main__":
    unittest.main()
