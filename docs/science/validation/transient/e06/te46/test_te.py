"""Tests de limites et de relecture pour le banc des premiers sauts."""

from io import StringIO
from pathlib import Path
import unittest

from choc import C, ECART, G, P, RHO, choc, enthalpie, jonction, racine
from confronter import lire, rapport
from lire_te import marques


class Sauts(unittest.TestCase):
    def test_flux_dans_le_repere_des_chocs(self):
        for n in (2, 3):
            calcul = jonction(n)
            for cle in ("incident_pa", "transmis_pa"):
                p = P + calcul[cle]
                u, r, v = choc(p)
                self.assertGreater(v, C)
                self.assertLess(v - u, (G * p / r)**0.5)
                for amont, aval in (
                        (RHO * v, r * (v-u)),
                        (P + RHO * v**2, p + r * (v-u)**2),
                        (enthalpie(P, RHO, v), enthalpie(p, r, v-u))):
                    self.assertLess(abs(aval/amont - 1), 1e-9)

    def test_bilan_jonction(self):
        for n in (2, 3):
            for ecart in (1, ECART):
                r = jonction(n, ecart)
                self.assertLess(r["defaut_masse"], 1e-9)
                self.assertLess(r["defaut_energie"], 1e-9)
                self.assertLess(r["reflexion"], 0)
                self.assertAlmostEqual(r["transmission"], 1 + r["reflexion"])

    def test_limite_faible(self):
        for n in (2, 3):
            r = jonction(n, 1)
            for cle, valeur in (("incident_pa", 0.5), ("transmis_pa", 1/(n+1)),
                                ("reflechi_pa", 1/(n+1)-0.5)):
                self.assertLess(abs(r[cle]/valeur - 1), 1e-4)

    def test_refus(self):
        for n, d in ((4, 15000), (2, 0), (3, -100)):
            with self.assertRaises(ValueError):
                jonction(n, d)
        with self.assertRaises(ValueError):
            racine(lambda x: x, 1, 2)


class Lecture(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.texte = Path(__file__).with_name("lectures.csv").read_text()
        cls.valeurs = lire(StringIO(cls.texte))

    def test_points_et_masquage(self):
        trait = {(i, 5) for i in range(-20, 31)}
        points = {(1, 7), (2, 8), (4, 6), (7, 9), (7, 10)}
        self.assertEqual(marques(trait | points, 0, 10, 0, 10), [(1, 7, 2, 8)])

    def test_lectures(self):
        self.assertEqual(len(self.valeurs), 45)
        sauts = list(rapport(self.valeurs))
        self.assertEqual(len(sauts), 33)
        self.assertTrue(all(a and r for *_, a, r in sauts))
        self.assertEqual([(f, t) for f, t, dt, _, _, m, _, _ in sauts if dt == 0 and m],
                         [(5, 2), (5, 3), (6, 3), (7, 2)])

    def test_retour(self):
        for dt in (-0.2, 0, 0.2):
            self.assertLess(self.valeurs[6, 4, "suite", dt][1], 0)
            self.assertGreater(self.valeurs[7, 4, "suite", dt][0], 0)
        self.assertLess(self.valeurs[6, 4, "retour", 0][1], self.valeurs[6, 4, "direct", 0][0])
        self.assertGreater(self.valeurs[7, 4, "retour", 0][0], self.valeurs[7, 4, "direct", 0][1])

    def test_refus_lectures(self):
        for contenu in (self.texte.rsplit("\n", 2)[0], self.texte + "5,2\n",
                        self.texte.replace("6033", "0")):
            with self.assertRaises(ValueError):
                lire(StringIO(contenu))


if __name__ == "__main__":
    unittest.main()
