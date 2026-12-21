"""Exporte les deux montages du banc E06 sur sa grille principale, en unités SI."""

import argparse
import csv
from math import isfinite
from pathlib import Path

from etude46 import GRILLES
from lignes import C, DUREE, L, LOIS, reponses

N, SIGMA = GRILLES[2]
POINTS = 1 + int(56 * L / C * N / DUREE)
COLONNES = [(loi, fond) for loi in LOIS for fond in (2, 3)]


def exporter(dossier):
    """Un CSV par réseau, mêmes instants pour les six variations de pression."""
    if dossier.exists():
        raise FileExistsError(f"Le chemin {dossier} existe déjà")
    traces = {loi: reponses(loi, N, SIGMA) for loi in LOIS}
    for loi, fond in COLONNES:
        for m in (1, 2):
            courbe = traces[loi][m, fond]
            if len(courbe) != POINTS or not all(map(isfinite, courbe)):
                raise ValueError(f"Série incomplète ou non finie, réseau {m}, P{fond}, {loi}")
    dossier.mkdir()
    for m in (1, 2):
        montage = "I" * m
        chemin = dossier / f"ondes46-{montage}.csv"
        with chemin.open("x", encoding="utf-8", newline="") as fichier:
            sortie = csv.writer(fichier)
            sortie.writerow(["montage", "temps_s"] + [
                f"dp{fond}_{loi}_pa" for loi, fond in COLONNES])
            courbes = [traces[loi][m, fond] for loi, fond in COLONNES]
            for i, valeurs in enumerate(zip(*courbes, strict=True)):
                sortie.writerow([montage, f"{i * DUREE / N:.11f}", *valeurs])


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("dossier", type=Path, help="Nouveau dossier à créer pour les deux CSV UTF-8")
    try:
        exporter(cli.parse_args().dossier)
    except (OSError, ValueError) as erreur:
        cli.error(str(erreur))
