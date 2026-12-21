"""Comparaison des deux calculs aux bornes graphiques, en Pa."""

import csv
from math import ceil, floor
from pathlib import Path

from choc import ECART, jonction
from lire_te import CADRES, ENTETE, fenetres


def lire(f):
    lecteur = csv.DictReader(f)
    if lecteur.fieldnames != list(ENTETE):
        raise ValueError("En-tête inattendu")
    donnees = {}
    for fig, cadres in CADRES.items():
        for tube, cadre in enumerate(cadres, 1):
            x0, x1, y0, y1 = cadre
            for phase, debut, fin in fenetres(tube):
                for dt in (-0.2, 0, 0.2):
                    ligne = next(lecteur, None)
                    cle = fig, tube, phase, dt
                    if not ligne or None in ligne or None in ligne.values() or (
                            int(ligne["figure"]), int(ligne["tube"]), ligne["phase"],
                            float(ligne["decalage_ms"])) != cle:
                        raise ValueError(f"Série incomplète ou désordonnée en {cle}")
                    xmin, xmax, ymin, ymax, bas, haut = map(int, (ligne[k] for k in ENTETE[4:10]))
                    centre, echelle = (y0 + y1)/2, 40000/(y1 - y0)
                    if (xmin != ceil(x0 + (debut + dt) * (x1 - x0) / 70) - 2
                            or xmax != floor(x0 + (fin + dt) * (x1 - x0) / 70) + 2
                            or not y0 < ymin <= ymax < y1
                            or bas != floor((centre - ymax - 2) * echelle)
                            or haut != ceil((centre - ymin + 2) * echelle)):
                        raise ValueError(f"Lecture incohérente en {cle}")
                    marques = []
                    for boite in ligne["marques_xy"].split():
                        a, b, c, d = map(int, boite.split("/"))
                        if not (a <= c and c >= xmin and a <= xmax and y0 < b <= d < y1):
                            raise ValueError("Marque hors cadre")
                        marques.append((floor((centre-d-2)*echelle), ceil((centre-b+2)*echelle)))
                    donnees[cle] = (bas, haut, marques)
    if next(lecteur, None) is not None:
        raise ValueError("Lignes en trop")
    return donnees


def rapport(donnees):
    for (figure, tube, phase, dt), (bas, haut, marques) in donnees.items():
        if phase != "direct":
            continue
        n = len(CADRES[figure]) - 1
        acoustique = ECART/2 if tube == 1 else ECART/(n+1)
        riemann = jonction(n)["incident_pa" if tube == 1 else "transmis_pa"]
        yield (figure, tube, dt, bas, haut, marques,
               bas <= acoustique <= haut, bas <= riemann <= haut)


if __name__ == "__main__":
    with Path(__file__).with_name("lectures.csv").open(newline="") as fichier:
        lectures = lire(fichier)
    print("Figure, tube, décalage (ms), bornes (Pa), marques, acoustique incluse, Riemann inclus")
    for resultat in rapport(lectures):
        print(*resultat)
    print("Figure, phase, décalage (ms), bornes (Pa) au tube court")
    for (fig, tube, phase, dt), (bas, haut, _) in lectures.items():
        if tube == 4:
            print(fig, phase, dt, bas, haut)
