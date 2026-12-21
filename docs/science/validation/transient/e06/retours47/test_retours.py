"""Contrôles numériques et relecture des confrontations publiques, sans accès réseau."""

from cmath import exp, sqrt
from fractions import Fraction
from unittest import TestCase

from comparer import LOIS, bilan, ecarts, lectures, lire, predictions
from detente import PAS, confronter, creux_elargis, difference, fonds, signaux
from lire import retour, verifier_trait
from trajets import (C, CAPTEURS, LONGUEURS, diffusion, echelons, encadrer,
                     pression, propagation, raccord, tube)


class Raccord(TestCase):
    def test_invariants(self):
        for a in ((-4, 3, 5), (1, 0, 0, 0), (3, -1, 4, -2)):
            b = raccord(a)
            self.assertEqual(len(set(x+y for x, y in zip(a, b))), 1)
            self.assertEqual(sum(a), sum(b))
            self.assertEqual(sum(x*x for x in a), sum(y*y for y in b))
            self.assertEqual(a, raccord(b))

    def test_terminaisons(self):
        for f in (5, 6, 7):
            L = LONGUEURS[:3 if f == 5 else 4]
            signes = (1,) + ((1 if f == 7 else -1),)*(len(L)-1)
            positions = (480,) + L[1:]
            traces = propagation(L, positions, signes, [(3100, 7500), (4160, -7500)], 20000)
            for i, voie in enumerate(traces[1:], 1):
                if f == 7:
                    self.assertEqual(next(iter(voie.items())), (3100+L[i], 7500))
                else:
                    self.assertFalse(voie)
        for m in (1, 2):
            tronc, p2, p3 = signaux(m)
            self.assertEqual(tronc, {0: Fraction(-980.665)})
            self.assertEqual(p2[(1+m)*150], Fraction(-980.665)*4/3)
            self.assertEqual(p3[300], Fraction(-980.665)*4/3)

    def test_temps_et_sauts(self):
        for f in (5, 6, 7):
            voies = tube(f)
            self.assertEqual(voies[0][2620], 7500)
            self.assertEqual(voies[0][3680], -7500)
            for i, voie in enumerate(voies[1:], 1):
                self.assertEqual(next(iter(voie.items())), (3100+CAPTEURS[i], 15000/len(voies)))
        for i in range(4):
            t, p = retour(i)
            a, b = [tube(f)[i] for f in (6, 7)]
            d = min(k for k in set(a) | set(b) if a.get(k) != b.get(k))
            self.assertEqual((d/C, b[d]-a[d]), (t, p))

    def test_laplace(self):
        # Somme des trajets vs résolution directe par admittances complexes.
        # Le front réfléchi dans la chambre et sa propre boucle sont distincts.
        for f in (5, 6, 7):
            for s in (600+700j, 500+4050j):
                g = (s + diffusion(.01)*sqrt(s)) / (1000*C)
                voies = tube(f, 32000)
                n = len(voies)
                r = [exp(-2*g*L)*(1 if i == 0 or f == 7 else -1)
                     for i, L in enumerate(LONGUEURS[:n])]
                source = 7500 * (exp(-3100*g)-exp(-4160*g))
                noeud = 2*source/(1+r[0])/sum((1-u)/(1+u) for u in r)
                for i, voie in enumerate(voies):
                    b = (noeud-(source if i == 0 else 0))/(1+r[i])
                    a = noeud-b
                    h = CAPTEURS[i]*g
                    direct = b*exp(-h)+a*exp(h)
                    chemins = sum(float(p)*exp(-g*d) for d, p in voie.items())
                    self.assertLess(abs(chemins-direct)/abs(direct), 1e-10)

    def test_causalite_et_encadrement(self):
        for beta in LOIS.values():
            ondes = echelons(tube(7)[3], C, beta)
            self.assertEqual(pression(ondes, ondes[0][0]-.001), 0)
            for a, b in ((12, 14), (26, 28), (57.4, 57.8)):
                bas, haut = encadrer(ondes, a, b)
                for j in range(21):
                    p = pression(ondes, a+(b-a)*j/20)
                    self.assertLessEqual(bas-1e-9, p)
                    self.assertLessEqual(p, haut+1e-9)


class Confrontation(TestCase):
    def test_continuite(self):
        verifier_trait({(0, 0), (1, 1), (2, 0)}, 0, 2)
        with self.assertRaises(ValueError):
            verifier_trait({(0, 0), (2, 0)}, 0, 2)

    def test_contraste(self):
        _, colonnes = lire()
        for i in range(4):
            a, b, p, q = lectures(colonnes, i, 2)
            t, amplitude = retour(i)
            self.assertLess(a, t)
            self.assertLess(t, b)
            self.assertLess(p, amplitude)
            self.assertLess(amplitude, q)
            self.assertEqual(predictions(i, 0), (t, t, amplitude, amplitude))
        t, _, _, haut = predictions(3, diffusion(.01))
        self.assertGreater(t, b)
        self.assertLess(haut, p)

    def test_ecarts(self):
        marques, _ = lire()
        self.assertEqual(len(marques), 11)
        for loi, centre, borne in (("idéal", 1689, 1010), ("10 mm", 828, 327), ("20 mm", 686, 183)):
            n, erreur, distance = bilan(ecarts(marques, C, LOIS[loi]))
            self.assertEqual((n, round(erreur), round(distance)), (842, centre, borne))

    def test_detentes(self):
        for m, i, erreur, _, durees, court, radial in confronter():
            self.assertLess(erreur, 12.4)
            self.assertEqual(radial["creux_ms"], court["creux_ms"])
            self.assertEqual(radial["elargis_ms"], court["elargis_ms"])
            t = court["creux_ms"]
            valide = [lo <= dt <= hi for dt, (lo, _, hi)
                      in zip(difference(t[1:], t[:-1]), durees, strict=True)]
            self.assertEqual(valide, [m == 1 or i == 2, m == 1])
            # Sensibilité de l'extraction à un pas temporel divisé par deux.
            ondes = echelons(signaux(m)[i-1], 343, diffusion(.005))
            p = [pression(ondes, j*PAS/2) for j in range(12539)]
            t2 = creux_elargis(p, PAS/2, fonds.mode(m, i)[0], 3-m)
            self.assertLessEqual(max(map(abs, difference(court["elargis_ms"], t2))), PAS)
