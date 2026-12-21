"""Relevés du PDF de William-Louis et al. avec Poppler et le cadrage te46."""

import csv
from hashlib import sha256
from math import ceil, floor
from pathlib import Path
from subprocess import run
import sys
from tempfile import TemporaryDirectory

from trajets import C, CAPTEURS, LONGUEURS

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "te46"))
from lire_te import CADRES, EMPREINTE, marques, masque


def retour(i):
    """Temps en ms et contraste fermé moins ouvert en Pa. Indices à partir de 0."""
    signe = -1 if i == 3 else 1
    return (3100 + 2 * LONGUEURS[3] + signe * CAPTEURS[i]) / C, 7500 if i == 3 else 3750


def verifier_trait(points, gauche, droite):
    """Vérifier que le trait continu traverse la fenêtre."""
    pile = [p for p in points if p[0] == gauche]
    reste = points.difference(pile)
    while pile:
        x, y = pile.pop()
        if x == droite:
            return
        for a in range(x-1, x+2):
            for b in range(y-1, y+2):
                if (a, b) in reste:
                    reste.remove((a, b))
                    pile.append((a, b))
    raise ValueError("Aucun trait continu dans la fenêtre")


def extraire(pdf):
    if sha256(pdf.read_bytes()).hexdigest() != EMPREINTE:
        raise ValueError("Édition du PDF inattendue")
    with TemporaryDirectory() as dossier:
        prefixe = Path(dossier) / "image"
        run(["pdfimages", "-f", "4", "-l", "6", str(pdf.resolve()), str(prefixe)], check=True)
        for figure, cadres in CADRES.items():
            pixel = masque(Path(f"{prefixe}-{figure-5:03d}.pbm"))
            for i, cadre in enumerate(cadres):
                x0, x1, y0, y1 = cadre
                # Les légendes descendent sous +10 kPa. Voir l'erratum du protocole.
                haut, bas = ceil(y0 + 5*(y1-y0)/16), floor((y0 + 3*y1)/4)
                gauche, droite = ceil(x0 + 20*(x1-x0)/70), floor(x0 + 65*(x1-x0)/70)
                points = {(x, y) for x in range(gauche-20, droite+21)
                          for y in range(haut, bas+1) if pixel(x, y)}
                if any(y in (haut, bas) for _, y in points):
                    raise ValueError("Tracé ou légende au bord de la fenêtre")
                verifier_trait(points, gauche-20, droite+20)
                for a, b, c, d in marques(points, gauche, droite, haut, bas):
                    if gauche <= a <= c <= droite:
                        yield figure, i+1, "marque", a, b, c, d
                if figure in (6, 7):
                    haut = ceil((3*y0 + y1)/4)
                    t, _ = retour(i)
                    # Toute la fenêtre de contraste, plus une marge horizontale.
                    debut = floor(x0 + (t-1)*(x1-x0)/70) - 4
                    fin = ceil(x0 + (t+1.5)*(x1-x0)/70) + 4
                    for x in range(debut, fin+1):
                        ys = [y for y in range(haut, bas+1) if pixel(x, y)]
                        if not ys or min(ys) == haut or max(ys) == bas:
                            raise ValueError("Tracé absent ou tronqué")
                        yield figure, i+1, "colonne", x, min(ys), x, max(ys)


if __name__ == "__main__":
    sortie = csv.writer(sys.stdout, lineterminator="\n")
    sortie.writerow(("figure", "tube", "type", "x_min", "y_min", "x_max", "y_max"))
    sortie.writerows(extraire(Path(sys.argv[1])))
