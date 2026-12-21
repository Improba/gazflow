"""Contrôles des lectures, des identités acoustiques et des résultats publiés."""

from io import StringIO
from math import cos, pi, sin, tan
import unittest

from comparer import (
    COEFFICIENTS, LECTURES, PAS, amplitude, front, lire, mesure, sensibilite,
)
from extraire import couleur
import fonds


class Fonds(unittest.TestCase):
    def test_continuite_du_debit_et_projection_independante(self):
        for m in (1, 2):
            t, p2 = fonds.mode(m, 2)
            theta = 2 * pi * 150 / (343 * t)
            self.assertTrue(0 < m * theta < pi / 2)
            self.assertAlmostEqual(1 / tan(theta), tan(theta) + tan(m * theta))
            self.assertAlmostEqual(p2 * cos(m * theta), fonds.mode(m, 3)[1] * cos(theta))
            # Intégration par points milieux des trois tubes.
            n = 2000
            valeurs = [sin(theta * (i + 0.5) / n) / sin(theta) for i in range(n)]
            for d in (1, m):
                valeurs.extend(cos(theta * (i + 0.5) / n) / cos(d * theta)
                                for i in range(n * d))
            projection = sum(valeurs) / sum(v * v for v in valeurs)
            self.assertAlmostEqual(200 * projection / cos(m * theta), p2, places=5)

    def test_periodes_et_amortissement(self):
        for m, t, tc, ratio in ((1, 4.464, 4.657, 0.582), (2, 5.753, 6.034, 0.541)):
            periode, _ = fonds.mode(m, 2)
            self.assertAlmostEqual(periode, t, places=3)
            corrige, attenuation = fonds.paroi(periode)
            self.assertAlmostEqual(corrige, tc, places=3)
            self.assertAlmostEqual(attenuation, ratio, places=3)
            self.assertEqual(fonds.paroi(periode, nu=0), (periode, 1))
            self.assertLess(attenuation, fonds.paroi(periode, gamma=1)[1])

    def test_oscillogrammes(self):
        for lecture, periode, ratio in zip(
            fonds.LECTURES, (4.766, 4.766, 6.134, 5.876), (0.550, 0.560, 0.517, 0.510),
            strict=True,
        ):
            bas, (duree, niveaux, relatif), haut = fonds.lire(*lecture[2:])
            self.assertAlmostEqual(duree, periode, places=3)
            self.assertAlmostEqual(relatif, ratio, places=3)
            self.assertTrue(bas[0] < duree < haut[0])
            self.assertTrue(bas[2] < relatif < haut[2] < 1)
            self.assertAlmostEqual(niveaux[-1] / niveaux[0], relatif)


class Jonctions(unittest.TestCase):
    def test_separation_des_couleurs(self):
        for i, pixel in enumerate(((28, 124, 193), (217, 73, 64),
                                    (133, 182, 73), (135, 90, 160))):
            self.assertEqual(couleur(*pixel), i)
        for n in (0, 100, 255):
            self.assertIsNone(couleur(n, n, n))

    def test_rejet_des_lectures_corrompues(self):
        contenu = LECTURES.read_text()
        for erreur in ("T1,159", "T1,158,nan", "T3,158"):
            with self.assertRaises(ValueError):
                list(lire(StringIO(contenu.replace("T1,158,", erreur + ",", 1))))

    def test_noeud_et_delai_synthetique(self):
        a, r, b, c = COEFFICIENTS
        self.assertAlmostEqual(a + r, b)
        self.assertAlmostEqual(b, c)
        self.assertAlmostEqual(a - r, b + c)
        for h in (4, 17):
            indices = (50 - h, 50 + h, 56, 56)
            courbes = [[0] * i + [v] * (145 - i) for i, v in zip(indices, COEFFICIENTS)]
            _, p, n, delais = mesure(courbes, 76, 0.5)
            self.assertEqual(p, COEFFICIENTS)
            self.assertEqual(n, (29,) * 4)
            self.assertEqual(delais, [6 * PAS] * 2)

    def test_masquage_et_censure(self):
        p = [0] * 20 + [-5, None, -5, None] + [-5] * 121
        self.assertEqual(front(p, 76, 0.5), 24)
        with self.assertRaises(ValueError):
            amplitude(p, 130)
        with self.assertRaises(ValueError):
            front([None, 5] * 73, 76, 0.5)

    def test_cinq_essais(self):
        with LECTURES.open() as f:
            essais = list(lire(f))
        for (nom, t0, courbes), rapport in zip(
            essais, (-0.367, -0.371, -0.369, -0.355, -0.351), strict=True,
        ):
            _, p, comptes, _ = mesure(courbes, t0, 0.5)
            self.assertAlmostEqual(p[1] / p[0], rapport, places=3)
            self.assertGreaterEqual(min(comptes), 26)
            bornes = sensibilite(courbes, t0)
            self.assertLess(bornes[0][1], -1 / 3)
            if nom.startswith("Y"):
                self.assertGreater(min(lo for lo, _ in bornes[-2:]), 150 / 330)
            if nom == "T1":
                s = courbes[2]
                self.assertEqual(front(s, t0, 0.5) - front(s, t0, 0.5, 1), 7)
