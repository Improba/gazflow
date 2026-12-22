"""Contrôles rapides de la confrontation à contraction imposée."""
import math
import os
import unittest

import contraction as c
from preparer import prepare


class Onde(unittest.TestCase):
    def test_graphique(self):
        for pixel, level in ((86, 0.5), (446, 0.05), (806, 0.005)):
            self.assertAlmostEqual(c.ordinate(pixel), level)
        with self.assertRaises(ValueError):
            c.ordinate(807)
        for n, (d, _, _) in c.MARKS.items():
            low, high = c.interval(n)
            self.assertLess(c.front(d, 0.62), c.interval(n, 16)[0])
            self.assertLess(c.front(d, 0.80), high)
            self.assertEqual(c.front(d, 0.80) >= low, n == 0.07)
            self.assertGreater(c.front(d, 0.80), c.interval(n, 16)[0])

    def test_frontiere(self):
        # Choisir un Mach de conduite connu et en déduire le rapport de sections.
        m = 0.2
        beta = m * (1.2 / (1 + m*m/5))**3
        self.assertAlmostEqual(c.front(27.6, beta), 1 - (1 + m/5)**-7)
        for d, cc in ((0, 0.8), (28, 0.8), (7.4, math.nan), (7.4, 1.1)):
            with self.assertRaises(ValueError):
                c.front(d, cc)

    def test_preparation(self):
        source = prepare(c.ROOT / "banc.cpp")
        self.assertEqual(source.count("constexpr double cc = 0.62;"), 1)
        self.assertIn("double ratio = cc * std::pow(diameter_mm/27.6, 2);", source)
        with self.assertRaises(ValueError):
            prepare(c.ROOT / "trace.csv")
        with self.assertRaisesRegex(ValueError, "colonnes"):
            c.read(c.ROOT / "trace.csv")


class Campagne(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.saved = c.read(c.HERE / "contraction.csv")
        cls.rows = c.read(os.environ["REJEU_CC"]) if os.getenv("REJEU_CC") else cls.saved
        cls.base = c.ref.read(c.ROOT / "trace.csv")

    def test_decisions(self):
        samples = list(c.ref.compare(self.rows))
        self.assertEqual(len(samples), 24)
        late = set()
        changed = set()
        for n, y, sensor, target, times in samples:
            with self.subTest(N=n, Y=y, prise=sensor):
                self.assertGreater(min(times), 0)
                outcomes = [c.ref.verdict(target, t) for t in times]
                if n == 0.07:
                    self.assertEqual(outcomes, ["tard"] * 3)
                    old = self.base[n, y, 880][f"t{sensor}_s"]
                    self.assertEqual(c.ref.verdict(target, old), "tôt")
                elif outcomes[-1] != "dans la plage":
                    self.assertEqual(outcomes[-1], "tard")
                    late.add((n, y, sensor))
                if outcomes[-2] != outcomes[-1]:
                    changed.add((n, y, sensor))
                self.assertLessEqual(abs(times[-1] - times[-2]), 0.05)
        self.assertEqual(changed, {(1, 1.5, 6)})
        self.assertEqual(late, {(0.4, 5.5, 3), (0.4, 1.5, 6), (1, 1.5, 6)})

    def test_erreurs_et_retards(self):
        summary = list(c.changes(self.base, self.rows))
        self.assertEqual([row[:7] for row in summary], [
            (True, False, 4, 4, 0, 0, 0),
            (True, True, 5, 4, 0, 0, 0),
            (False, False, 6, 1, 6, 0, 0),
            (False, True, 9, 2, 6, 0, 1),
        ])
        self.assertAlmostEqual(max(r[-1] for r in summary), 0.043, delta=0.0005)
        obs = c.ref.observations()
        for n in c.ref.OPENINGS:
            delay = self.rows[n, 5.5, 880]["t6_s"] - self.rows[n, 0, 880]["t6_s"]
            self.assertAlmostEqual(delay, obs[n, 5.5, 6] - obs[n, 0, 6], delta=2*c.ref.BAND)

    def test_rejeu(self):
        self.assertEqual(len(self.rows), 36)
        if os.getenv("REJEU_CC"):
            for key, row in self.rows.items():
                for field, value in row.items():
                    with self.subTest(cas=key, colonne=field):
                        self.assertTrue(math.isclose(value, self.saved[key][field],
                                                     rel_tol=1e-8, abs_tol=1e-10))


if __name__ == "__main__":
    unittest.main()
