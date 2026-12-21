"""Deux réseaux pneumatiques. Comparaison des intervalles et des décalages entre fonds."""

from itertools import product
from pathlib import Path
from statistics import mean
import sys

from trajets import diffusion, echelons, pression, propagation

DOSSIER = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(DOSSIER / "ondes45"), str(DOSSIER / "ondes46")]
import fonds
from lignes import reponses
from moteur.analyser import cycles

PAS = 128 / 32768  # ms


def signaux(m):
    longueurs = (150, 150*m, 150)
    return propagation(longueurs, longueurs, (-1, 1, 1), [(150, -980.665)], 56*150)


def temps(x, grille):
    """Minimum, valeur centrale et maximum sur trois graduations de 5 ms."""
    a, b = grille
    candidats = [15 * (x+dx-a-da)/(b+db-a-da)
                 for dx, da, db in product((-5, 5), (-2, 2), (-2, 2))]
    return min(candidats), 15*(x-a)/(b-a), max(candidats)


def intervalles(points, grille):
    largeur = grille[1] - grille[0]
    for gauche, droite in zip(points, points[1:]):
        distance = droite[0] - gauche[0]
        yield tuple(15*(distance + 10*s)/(largeur - 4*s) for s in (-1, 0, 1))


def creux_elargis(p, pas, periode, debut):
    """Minimum sur un cycle entier autour de chaque creux attendu."""
    resultats = []
    for n in range(debut, debut+3):
        indices = [j for j in range(len(p)) if n*periode <= j*pas < (n+1)*periode]
        if len(p)*pas < (n+1)*periode:
            raise ValueError("Cycle élargi incomplet")
        resultats.append(pas * min(indices, key=p.__getitem__))
    return resultats


def confronter():
    reference = reponses("complet", 32768, 128)
    for m, i, grille, _, points in fonds.LECTURES:
        ondes = echelons(signaux(m)[i-1], 343, diffusion(.005))
        ref = reference[m, i]
        p = [pression(ondes, j*PAS) for j in range(len(ref))]
        ecart = mean(abs(a-b) for a, b in zip(p, ref, strict=True))
        periode = fonds.mode(m, i)[0]
        trajet, radial = [cycles(v, PAS, periode, 3-m) for v in (p, ref)]
        for v, resultat in ((p, trajet), (ref, radial)):
            resultat["elargis_ms"] = creux_elargis(v, PAS, periode, 3-m)
        yield (m, i, ecart, [temps(x, grille) for x, *_ in points],
               list(intervalles(points, grille)),
               trajet, radial)


def difference(a, b):
    return [x-y for x, y in zip(a, b, strict=True)]


if __name__ == "__main__":
    for m, i, ecart, lectures, durees, simple, complet in confronter():
        print(f"Réseau {m} P{i}, écart moyen absolu à la diffusion radiale {ecart:.3f} Pa")
        print("Intervalles lus (ms)", durees)
        for modele in (simple, complet):
            t = modele["creux_ms"]
            print("Intervalles calculés (ms)", difference(t[1:], t[:-1]), modele)
        if i == 2:
            repere, trajet, radial = lectures, simple["creux_ms"], complet["creux_ms"]
        else:
            print("Décalages P3-P2 lus (ms)",
                  [difference(a, b[::-1]) for a, b in zip(lectures, repere, strict=True)])
            print("Décalages P3-P2 calculés (ms)", difference(simple["creux_ms"], trajet),
                  difference(complet["creux_ms"], radial))
