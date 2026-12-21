"""Contrôles du dépouillement des deux fonds."""

from io import StringIO
from math import cos, pi
import unittest

import analyser


def trace():
    lignes = [",".join(analyser.ENTETE)]
    for m in (1, 2):
        periode = analyser.fonds.mode(m, 2)[0]
        for n in analyser.GRILLES:
            for i in range(28 * n + 1):
                p = 101325 + 980.665 * cos(2 * pi * i * 300 / (343 * n * periode))
                lignes.append(f"{m},{n},{i},{p},{p},0.01,-1e-14")
    return "\n".join(lignes)


class Depouillement(unittest.TestCase):
    def test_periode_amplitude_et_bord(self):
        p = [101325 + 490.3325 * cos(2 * pi * i / 20) for i in range(100)]
        r = analyser.cycles(p, 0.25, 5, 2)
        self.assertAlmostEqual(r["periode_ms"], 5)
        self.assertEqual(r["creux_ms"], [12.5, 17.5, 22.5])
        for valeur in r["excursions_mmce"]:
            self.assertAlmostEqual(valeur, 100)
        self.assertEqual(r["rapport"], 1)
        self.assertFalse(r["bords"])
        self.assertEqual(analyser.cycles(p, 0.25, 5, 0)["bords"], [0])

    def test_comparaison_aux_instants_communs(self):
        resultats = list(analyser.rapport(analyser.lire(StringIO(trace()))))
        self.assertEqual(len(resultats), 12)
        for r in resultats:
            self.assertEqual(r["bilan_max_sur_stock"], 1e-14)
            if r["N"] < 32:
                self.assertEqual(r["ecart_moyen_absolu_vers_2N_pa"], 0)
            else:
                self.assertIsNone(r["ecart_moyen_absolu_vers_2N_pa"])

    def test_refus_signal_incomplet_ou_constant(self):
        for p in ([1] * 10, [2] * 100):
            with self.assertRaises(ValueError):
                analyser.cycles(p, 0.25, 5, 2)

    def test_refus_trace_invalide(self):
        texte = trace()
        for s in (texte[:500], texte.replace("1,8,1,", "1,8,2,", 1),
                  texte.replace("-1e-14", "nan", 1), texte + "\nextra"):
            with self.assertRaises(ValueError):
                analyser.lire(StringIO(s))
