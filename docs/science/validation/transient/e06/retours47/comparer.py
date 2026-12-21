"""Confrontation des retours de William-Louis et al. aux lectures archivées."""

import csv
from collections import defaultdict
from math import ceil, floor
from pathlib import Path
from statistics import mean

from lire import CADRES, retour
from trajets import C, diffusion, echelons, encadrer, pression, tube

LOIS = {"idéal": 0, "10 mm": diffusion(.010), "20 mm": diffusion(.020)}


def lire():
    boites = defaultdict(list)
    colonnes = defaultdict(dict)
    with Path(__file__).with_name("lectures.csv").open(newline="", encoding="utf-8") as f:
        lignes = csv.reader(f)
        next(lignes)
        for fig, voie, type_, *coord in lignes:
            cle = int(fig), int(voie)-1
            x, y, u, v = map(int, coord)
            if type_ == "marque":
                boites[cle].append((x, y, u, v))
            elif type_ == "colonne" and x == u:
                colonnes[cle][x] = (y, v)
            else:
                raise ValueError("Lecture inconnue")
    return boites, colonnes


def convertir(fig, i, boite, marge):
    """Intervalles de temps (ms) et de variation de pression (Pa)."""
    x0, x1, y0, y1 = CADRES[fig][i]
    x, y, u, v = boite
    dt, dp, centre = 70/(x1-x0), 40000/(y1-y0), (y0+y1)/2
    return ((x-x0-marge)*dt, (u-x0+marge)*dt,
            (centre-v-marge)*dp, (centre-y+marge)*dp)


def bande(colonnes, fig, i, t, marge):
    x0, x1, _, _ = CADRES[fig][i]
    x = x0 + t*(x1-x0)/70
    ys = [colonnes[fig, i][k] for k in range(ceil(x-marge), floor(x+marge)+1)]
    boite = x, min(a for a, _ in ys), x, max(b for _, b in ys)
    return convertir(fig, i, boite, marge)[2:]


def contraste(i, bornes):
    """Premiers passages (possible, certain) et enveloppe tardive."""
    t0, amplitude = retour(i)
    possible = certain = None
    niveaux = []
    for k in range(-100, 151):
        t = t0 + k/100
        bas, haut = bornes(t)
        if k <= 100:
            if possible is None and haut >= amplitude/2:
                possible = t
            if certain is None and bas >= amplitude/2:
                certain = t
        if k >= 80:
            niveaux.extend((bas, haut))
    return possible, certain, min(niveaux), max(niveaux)


def lectures(colonnes, i, marge):
    def bornes(t):
        a, b = bande(colonnes, 6, i, t, marge)
        c, d = bande(colonnes, 7, i, t, marge)
        return c-b, d-a

    return contraste(i, bornes)


def predictions(i, beta):
    ouvert, ferme = (echelons(tube(f, 7000)[i], C, beta) for f in (6, 7))

    def bornes(t):
        delta = pression(ferme, t) - pression(ouvert, t)
        return delta, delta

    return contraste(i, bornes)


def ecarts(boites, c, beta):
    """Écart des centres et distance minorée entre intervalles, Pa."""
    for f in (5, 6, 7):
        for i, voie in enumerate(tube(f, int(66*c))):
            ondes = echelons(voie, c, beta)
            for boite in boites[f, i]:
                a, b, p, q = convertir(f, i, boite, 2)
                debut, fin = encadrer(ondes, a, b)
                t = (a+b)/2
                residu = pression(ondes, t) - (p+q)/2
                yield f, i+1, t, abs(residu), max(0., p-fin, debut-q)


def bilan(ecarts):
    valeurs = list(ecarts)
    return len(valeurs), mean(v[3] for v in valeurs), mean(v[4] for v in valeurs)


if __name__ == "__main__":
    marques, colonnes = lire()
    print("Tube, origine, premiers passages en ms, plage de contraste en Pa")
    for i in range(4):
        for marge in (1, 2, 3):
            print(i+1, marge, "px", *lectures(colonnes, i, marge))
        for nom, beta in LOIS.items():
            print(i+1, nom, *predictions(i, beta))
    print("Célérité, loi, groupe, nombre de marques, erreur centrale et distance en Pa")
    for c in (C, 330, 355):
        for nom, beta in LOIS.items():
            valeurs = list(ecarts(marques, c, beta))
            print(c, nom, "ensemble", *bilan(valeurs))
            for groupe, filtre in (("avant 40 ms", lambda r: r[2] < 40),
                                   ("dès 40 ms", lambda r: r[2] >= 40)):
                print(c, nom, groupe, *bilan(filter(filtre, valeurs)))
            if c == C:
                for f, i in marques:
                    print(c, nom, f, i+1, *bilan(r for r in valeurs if r[:2] == (f, i+1)))
