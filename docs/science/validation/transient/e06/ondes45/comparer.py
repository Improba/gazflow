"""Confrontation acoustique, pressions en kPa et temps en ms."""

import csv
from itertools import groupby
import math
from pathlib import Path
from statistics import median

from extraire import ENTETE, PANNEAUX

LECTURES = Path(__file__).with_name("lectures.csv")
PAS = 40 / 579
KPA = 2 / 45
COEFFICIENTS = (1, -1 / 3, 2 / 3, 2 / 3)


def lire(fichier):
    lignes = csv.reader(fichier)
    if tuple(next(lignes)) != ENTETE:
        raise ValueError("En-tête inattendu")
    groupes = groupby(lignes, lambda l: l[0])
    for (nom, _, gauche, droite, zero), (essai, groupe) in zip(PANNEAUX, groupes, strict=True):
        if nom != essai:
            raise ValueError("Panneau absent ou mal identifié")
        courbes = [[], [], [], []]
        colonnes = [x for x in range(gauche, droite) if 76 <= 70 + (x - gauche) * PAS <= 86]
        for x, ligne in zip(colonnes, groupe, strict=True):
            if len(ligne) != 6 or int(ligne[1]) != x:
                raise ValueError("Colonne absente ou invalide")
            for courbe, pixel in zip(courbes, ligne[2:]):
                if pixel and not zero - 270 <= float(pixel) <= zero + 135:
                    raise ValueError("Ordonnée hors cadre")
                courbe.append((zero - float(pixel)) * KPA if pixel else None)
        yield essai, 70 + (colonnes[0] - gauche) * PAS, courbes


def front(p, t0, fraction, duree=3):
    niveau = median(v for i, v in enumerate(p)
                    if v is not None and 82 <= t0 + i * PAS <= 84)
    seuil = fraction * abs(niveau)
    for i in range(len(p) - duree + 1):
        if all(v is not None and abs(v) >= seuil for v in p[i:i+duree]):
            return i
    raise ValueError("Front illisible")


def amplitude(p, i):
    fenetre = p[i + math.ceil(1 / PAS):i + math.floor(3 / PAS) + 1]
    if len(fenetre) != math.floor(3 / PAS) - math.ceil(1 / PAS) + 1:
        raise ValueError("Fenêtre tronquée")
    valeurs = [v for v in fenetre if v is not None]
    return median(valeurs), len(valeurs)


def mesure(courbes, t0, fraction):
    indices = [front(p, t0, fraction) for p in courbes]
    pressions, comptes = zip(*(amplitude(p, i) for p, i in zip(courbes, indices)))
    a, r, u, v = indices
    delais = [(i - (a + r) / 2) * PAS for i in (u, v)]
    return [t0 + i * PAS for i in indices], pressions, comptes, delais


def sensibilite(courbes, t0):
    """Sensibilités combinées aux trois seuils et à une erreur d'un pixel."""
    ratios = [[], [], []]
    delais = [[], []]
    for fraction in (0.3, 0.5, 0.7):
        *_, dt = mesure(courbes, t0, fraction)
        for k, valeur in enumerate(dt):
            delais[k].extend((valeur - 2 * PAS, valeur + 2 * PAS))
        intervalles = []
        for p in courbes:
            i = front(p, t0, fraction)
            valeurs = [amplitude(p, i + dx)[0] for dx in (-1, 0, 1)]
            intervalles.append((min(valeurs) - KPA, max(valeurs) + KPA))
        for k, sorties in enumerate(intervalles[1:]):
            ratios[k].extend(v / a for v in sorties for a in intervalles[0])
    return [(min(s), max(s)) for s in ratios + delais]


if __name__ == "__main__":
    print("Délais du modèle (ms)", [round(150 / c, 3) for c in (330, 343, 355)])
    with LECTURES.open() as f:
        for cas, debut, signaux in lire(f):
            t, p, n, dt = mesure(signaux, debut, 0.5)
            print(cas, "incidente, réfléchie, transmise a, transmise b")
            print("Front à 50 % (ms)", [round(v, 3) for v in t])
            print("Décalage depuis le premier passage isolé (pixels)", [
                front(s, debut, 0.5) - front(s, debut, 0.5, 1) for s in signaux
            ])
            print("Médianes (kPa)", [round(v, 3) for v in p], "colonnes", n)
            print("Calcul moins lecture (kPa)", [
                round(p[0] * gain - v, 3) for gain, v in zip(COEFFICIENTS, p)
            ])
            print("Rapports", [round(v / p[0], 3) for v in p[1:]],
                  "délais (ms)", [round(v, 3) for v in dt])
            print("Sensibilité des rapports et délais", [
                (round(a, 3), round(b, 3)) for a, b in sensibilite(signaux, debut)
            ])
