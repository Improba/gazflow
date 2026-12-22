"""Contrôles du banc à convection variable et de la trace conservée."""
import math
import os
import unittest

import debit as d
from preparer import prepare


class Banc(unittest.TestCase):
    def test_isoler_la_fermeture(self):
        source = prepare(d.ROOT / "banc.cpp")
        self.assertIn("double ratio = 0.8 *", source)
        self.assertIn("std::abs(x.q) * D / mu_air", source)
        self.assertIn("check_coefficient();", source)
        self.assertNotIn("lectures.csv", source)
        with self.assertRaisesRegex(ValueError, "version"):
            prepare(d.ROOT / "trace.csv")
        with self.assertRaisesRegex(ValueError, "colonnes"):
            d.read(d.ROOT / "paroi-25.csv")


class Campagne(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.saved = d.read(d.HERE / "debit.csv")
        cls.rows = d.read(os.environ["REJEU_DEBIT"]) if os.getenv("REJEU_DEBIT") else cls.saved

    def test_rejeu(self):
        self.assertEqual(len(self.rows), 36)
        if os.getenv("REJEU_DEBIT"):
            for key, row in self.rows.items():
                for field, value in row.items():
                    with self.subTest(cas=key, colonne=field):
                        self.assertTrue(math.isclose(value, self.saved[key][field],
                                                     rel_tol=1e-8, abs_tol=1e-10))

    def test_rejets(self):
        original = self.rows[0.07, 5.5, 880]
        for field, value, reason in [
            ("chaleur_J", 0, "bilan"),
            ("rejet_kg", original["rejet_kg"] + 1e-5, "bilan"),
            ("defaut_E_bras", 1.1e-9, "bilan"),
            ("defaut_m_bras", 1.1e-9, "bilan"),
            ("CFL", 0.501, "domaine"),
            ("t3_s", -1, "date"),
            ("tronc_J", 1e9, "chaleur"),
            ("bras_Qabs_lam_J", -1, "chaleur"),
            ("bras_Re_max", float("nan"), "non fini"),
            ("tronc_h_max_W_m2K", 0, "incompatible"),
        ]:
            with self.subTest(colonne=field), self.assertRaisesRegex(ValueError, reason):
                d.validate([{**original, field: value}])
        with self.assertRaisesRegex(ValueError, "doublon"):
            d.validate([original, original])
        with self.assertRaisesRegex(ValueError, "incomplète"):
            d.validate([original])

    def test_decisions_et_maillage(self):
        improved, sensitive = set(), set()
        samples = list(d.ref.compare(self.rows))
        self.assertEqual(len(samples), 24)
        for n, y, sensor, target, times in samples:
            with self.subTest(N=n, Y=y, prise=sensor):
                self.assertEqual([d.ref.verdict(target, t) for t in times], ["tard"] * 3)
                old = d.ADIABATIC[n, y, 880][f"t{sensor}_s"]
                if abs(times[-1]-target) < abs(old-target):
                    improved.add((n, y, sensor))
                if abs(times[-1]-times[-2]) > 0.05:
                    sensitive.add((n, y, sensor))
        self.assertEqual(improved, {(0.07, 0, 3), (0.07, 5.5, 3)})
        self.assertEqual(sensitive, {
            (0.4, 0, 4), (0.4, 5.5, 4), (0.4, 5.5, 5), (0.4, 1.5, 6), (0.4, 5.5, 6),
            (1, 0, 6), (1, 1.5, 6), (1, 5.5, 6),
        })

    def test_retards(self):
        obs = d.ref.observations()
        for n in d.ref.OPENINGS:
            delay = self.rows[n, 5.5, 880]["t6_s"] - self.rows[n, 0, 880]["t6_s"]
            target = obs[n, 5.5, 6] - obs[n, 0, 6]
            self.assertEqual(abs(delay-target) <= 2*d.ref.BAND, n != 0.07)

    def test_repartition(self):
        for (n, y, grid), row in self.rows.items():
            if grid == 880 and y > 0:
                with self.subTest(N=n, Y=y):
                    self.assertGreater(row["chaleur_J"], row["tronc_J"])
                    self.assertGreater(row["tronc_J"] / row["chaleur_J"], 0.985)
                    trunk = d.bins(row, "tronc")
                    self.assertGreater(trunk[-1] / sum(trunk), 0.93)
                    arms = d.bins(row, "bras")
                    self.assertGreater(arms[0] / sum(arms), 0.52)
        case = self.rows[0.07, 5.5, 880]
        self.assertAlmostEqual(case["t6_s"], 11.08476, delta=0.00001)
        self.assertAlmostEqual(case["chaleur_J"], 34475.5, delta=0.1)
        self.assertAlmostEqual(case["tronc_J"], 33972, delta=0.1)


if __name__ == "__main__":
    unittest.main()
