"""Contrôles du modèle de lignes et de son inversion, bibliothèque standard."""

import cmath
import json
from pathlib import Path
import unittest

from lignes import C, DUREE, ECHELON, GAMMA, L, NU, RAYON
from lignes import bilan, diffusion, ligne, reponses, reseau, synthese
from etude46 import etude, GRILLES


class Physique(unittest.TestCase):
    def test_diffusion(self):
        # Série entière indépendante pour de petits arguments complexes.
        for q in (0, 1, 2j, 6 + 30j, -1j):
            def serie(v):
                somme = terme = 1
                for k in range(1, 40):
                    terme *= q / (4 * k * (k + v))
                    somme += terme
                return somme

            self.assertLess(abs(diffusion(q) - serie(1) / serie(0)), 1e-13)
        for k in range(9):  # au-delà du dernier point de fréquence utilisé
            q = (128 + 1j * 10**k) * RAYON**2 / NU
            self.assertLess(abs(diffusion(q) - diffusion(q, 2)), 1e-13)

    def test_limites(self):
        s = 1e-6
        z, y = ligne(s, "complet")
        self.assertAlmostEqual(z * C * RAYON**2 / (8 * NU), 1, places=6)
        self.assertAlmostEqual(y * C / s, GAMMA, places=6)
        for m in (1, 2):
            self.assertEqual(reseau(m, 0), (1, 1, 0))
            for p in reseau(m, cmath.sqrt(z * y))[:2]:
                self.assertAlmostEqual(p, 1, places=8)

    def test_quasi_statique(self):
        for s in (0, 1e-20, 1e-16j, 1e-14, 1e-12 + 1e-12j):
            z, y = ligne(s, "complet")
            q = s * RAYON**2 / NU
            self.assertLess(abs(z * C * RAYON**2 / NU - (8 + 4 * q / 3)), 4e-15)
            self.assertLess(abs(y * C - s * GAMMA), 1e-24)
        for q in (0.999999, 1j, 1.000001j):
            s = q * NU / RAYON**2
            z, _ = ligne(s, "complet")
            self.assertLess(abs(z * C * (1 - diffusion(q)) / s - 1), 5e-15)

    def test_bilan_hors_domaine(self):
        for loi, f, n in [("ideal", 175, 512), ("complet", 0, 512),
                          ("complet", 175, 3), ("visqueux", 175, 0)]:
            with self.assertRaises(ValueError):
                bilan(1, loi, f, n)

    def test_bilan_harmonique(self):
        for m in (1, 2):
            for loi in ("visqueux", "complet"):
                for f in (175, 225, 1000, 5000):
                    b = bilan(m, loi, f)
                    self.assertGreater(b["entree_pa2"], 0)
                    self.assertGreater(b["visqueux_pa2"], 0)
                    self.assertEqual(b["thermique_pa2"] > 0, loi == "complet")
                    self.assertLess(b["defaut_relatif"], 1e-6)

    def test_symetrie_et_conjugaison(self):
        s = 128 + 3500j
        z, y = ligne(s, "complet")
        self.assertEqual(ligne(s.conjugate(), "complet"), (z.conjugate(), y.conjugate()))
        h2, h3, _ = reseau(1, cmath.sqrt(z * y))
        self.assertEqual(h2, h3)


class Inversion(unittest.TestCase):
    def test_synthese(self):
        a = [complex(k, k**2) for k in range(8)]
        for i, v in enumerate(synthese(a)):
            direct = sum(x * cmath.exp(2j * cmath.pi * i * k / 8) for k, x in enumerate(a))
            self.assertLess(abs(v - direct), 1e-12)

    def test_premiere_marche_sans_pertes(self):
        n = 8192
        for (m, voie), p in reponses("ideal", n).items():
            trajet = 1 + (m if voie == 2 else 1)
            for d, valeur in ((trajet - 1, 0), (trajet + 1, 4 / 3)):
                i = round(d * L / C * n / DUREE)
                self.assertLess(abs(p[i] / ECHELON - valeur), 0.001)

    def test_refus(self):
        with self.assertRaises(ValueError):
            reponses("complet", 127)
        with self.assertRaises(ValueError):
            reponses("ideal", 32, sigma=0)
        with self.assertRaises(ValueError):
            ligne(1, "inconnue")
        with self.assertRaises(ValueError):
            reseau(3, 0)

    def test_rejeu(self):
        archive = json.loads(Path(__file__).with_name("resultats.json").read_text())
        calcul = etude()
        self.assertEqual(len(calcul["bilans"]), 12)
        for b in calcul["bilans"]:
            self.assertGreater(b["entree_pa2"], 0)
            self.assertLess(b["defaut_relatif"], 1e-6)
        self.assertEqual(set(calcul["voies"]), {"visqueux", "complet", "rampe"})
        for voies in calcul["voies"].values():
            self.assertEqual([(v["m"], v["fond"]) for v in voies],
                             [(1, 2), (1, 3), (2, 2), (2, 3)])
            for v in voies:
                self.assertTrue(v["stable"])
                self.assertEqual(tuple((g["n"], g["sigma"]) for g in v["grilles"]), GRILLES)

        def verifier(a, b):
            if isinstance(b, dict):
                self.assertEqual(a.keys(), b.keys())
                for cle in b:
                    verifier(a[cle], b[cle])
            elif isinstance(b, list):
                for x, y in zip(a, b, strict=True):
                    verifier(x, y)
            elif isinstance(b, float):
                self.assertAlmostEqual(a, b, delta=max(1e-10, 5.1e-6 * abs(b)))
            else:
                self.assertEqual(a, b)

        verifier(calcul, archive)


if __name__ == "__main__":
    unittest.main()
