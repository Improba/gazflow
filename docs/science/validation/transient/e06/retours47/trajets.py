"""Propagation acoustique avec ou sans pertes. Distances entières en mm, sauts en Pa."""

from collections import defaultdict
from fractions import Fraction
from heapq import heappop, heappush
from math import erfc, sqrt

C = sqrt(1.4 * 100000 / 1.23)
CAPTEURS = (480, 520, 480, 430)
LONGUEURS = (3630, 2595, 1725, 845)


def raccord(incidents):
    """Ondes sortantes pour des branches de même impédance."""
    pression = 2 * sum(incidents, Fraction()) / len(incidents)
    return tuple(pression - a for a in incidents)


def propagation(longueurs, capteurs, signes, source, fin):
    """Injecter des fronts sur la première voie avant le nœud, puis suivre les échos.

    source contient les couples (distance à l'arrivée au nœud, saut).
    Le capteur de cette voie doit être entre la source et le nœud.
    fin est le trajet maximal, capteurs compris.
    """
    n = len(longueurs)
    if not (n == len(capteurs) == len(signes) and n >= 2
            and all(L > 0 and 0 <= x <= L and s in (-1, 1)
                    for x, L, s in zip(capteurs, longueurs, signes))):
        raise ValueError("Géométrie ou réflexion invalide")
    file = []
    signaux = [defaultdict(Fraction) for _ in longueurs]

    def lancer(i, trajet, saut):
        if trajet - capteurs[i] <= fin and saut:
            heappush(file, (trajet, i, saut))

    for d, a in source:
        if d < capteurs[0]:
            raise ValueError("Capteur en amont de la source")
        lancer(0, d, Fraction(a))
    while file:
        d = file[0][0]
        entrants = [Fraction()] * n
        while file and file[0][0] == d:
            _, i, saut = heappop(file)
            signaux[i][d - capteurs[i]] += saut
            entrants[i] += saut
        if d > fin:
            continue
        for i, saut in enumerate(raccord(entrants)):
            if d + capteurs[i] <= fin:
                signaux[i][d + capteurs[i]] += saut
            lancer(i, d + 2 * longueurs[i], signes[i] * saut)
    return [dict(sorted((d, p) for d, p in voie.items() if p)) for voie in signaux]


def tube(figure, fin=25000):
    """William-Louis et al. Une impulsion de largeur 2 × 530 mm."""
    signes = {5: (1, -1, -1), 6: (1, -1, -1, -1), 7: (1, 1, 1, 1)}[figure]
    n = len(signes)
    return propagation(LONGUEURS[:n], CAPTEURS[:n], signes, [(3100, 7500), (4160, -7500)], fin)


def plateaux(voie):
    pression = 0
    for d, saut in voie.items():
        pression += saut
        yield d, pression


def diffusion(d):
    """Coefficient de la correction de couche limite mince. D en mètres."""
    return 2 * sqrt(15e-6) * (1 + 0.4/sqrt(0.71)) / d


def echelons(signal, c=C, beta=0):
    """Liste de triplets (arrivée en ms, saut en Pa, coefficient de diffusion)."""
    return [(d/c, float(a), beta * (d/c) / (2 * sqrt(1000))) for d, a in sorted(signal.items())]


def facteur(dt, b):
    if dt < 0:
        return 0.
    if b == 0:
        return 1.
    return erfc(b / sqrt(dt)) if dt else 0.


def pression(ondes, t):
    """Variation en Pa à t en ms. Limite à droite sur une discontinuité."""
    return sum(a * facteur(t-t0, b) for t0, a, b in ondes if t0 <= t)


def encadrer(ondes, debut, fin):
    """Bornes par monotonie de chaque échelon, sur tout l'intervalle."""
    bas = haut = 0.
    for t0, a, b in ondes:
        if t0 > fin:
            break
        p = a * facteur(debut-t0, b)
        q = a * facteur(fin-t0, b)
        bas += min(p, q)
        haut += max(p, q)
    return bas, haut


if __name__ == "__main__":
    import csv
    import sys

    sortie = csv.writer(sys.stdout, lineterminator="\n")
    sortie.writerow(("figure", "tube", "trajet_mm", "temps_ms", "saut_pa", "pression_relative_pa"))
    for fig in (5, 6, 7):
        for numero, signal in enumerate(tube(fig, int(70 * C)), 1):
            for d, p in plateaux(signal):
                sortie.writerow((fig, numero, d, f"{d/C:.6f}", f"{float(signal[d]):.6f}", f"{float(p):.6f}"))
