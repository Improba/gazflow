"""Lecture des figures 5 à 7 par leurs masques PBM natifs. Aucun tracé reproduit."""

import csv
from hashlib import sha256
from math import ceil, floor
from pathlib import Path
from subprocess import run
import sys
from tempfile import TemporaryDirectory

from choc import C

EMPREINTE = "20f68b37f31b74c52f78519c8a198da53c6649471b45499de67cd63c8caee5c3"
# Ordre des tubes 1 (près du nœud), 2, 3 et éventuellement 4.
# Coordonnées des cadres, origine haute gauche, indices commençant à zéro.
# x(0), x(70 ms), y(+20 kPa), y(-20 kPa).
CADRES = {
    5: [(186, 1779, 484, 905), (186, 1779, 952, 1374), (186, 1779, 1415, 1840)],
    6: [(171, 1767, 488, 910), (170, 1765, 969, 1392), (170, 1766, 1425, 1849),
        (171, 1767, 1894, 2319)],
    7: [(179, 1778, 492, 915), (178, 1777, 961, 1385), (177, 1776, 1443, 1866),
        (170, 1769, 1919, 2343)],
}
ENTETE = ("figure", "tube", "phase", "decalage_ms", "x_min", "x_max", "y_min", "y_max",
          "min_pa", "max_pa", "marques_xy")


def masque(fichier):
    with fichier.open("rb") as f:
        if f.readline() != b"P4\n":
            raise ValueError("Format PBM binaire attendu")
        largeur, hauteur = map(int, f.readline().split())
        pas = (largeur + 7) // 8
        data = f.read()
    if len(data) != pas * hauteur:
        raise ValueError("Masque incomplet")
    # Masque de pochoir inversé dans cette édition.
    return lambda x, y: not data[y * pas + x // 8] & (128 >> (x % 8))


def marques(points, gauche, droite, haut, bas):
    """Composantes isolées, avec garde de 20 colonnes autour de la fenêtre."""
    reste = points.copy()
    trouvees = []
    while reste:
        origine = reste.pop()
        pile = [origine]
        bloc = []
        while pile:
            x, y = pile.pop()
            bloc.append((x, y))
            for i in range(x-1, x+2):
                for j in range(y-1, y+2):
                    if (i, j) in reste:
                        reste.remove((i, j))
                        pile.append((i, j))
        if (all(gauche-20 < x < droite+20 and haut < y < bas for x, y in bloc)
                and any(gauche <= x <= droite for x, y in bloc)):
            xs, ys = zip(*bloc)
            trouvees.append((min(xs), min(ys), max(xs), max(ys)))
    return sorted(trouvees)


def fenetres(tube):
    t = 1000 * (3.10 + (-0.48, 0.52, 0.48, 0.43)[tube - 1]) / C
    yield "direct", t + 0.8, t + 2.0
    if tube == 4:
        retour = 1000 * (3.10 + 2 * 0.845 - 0.43) / C
        yield "retour", retour + 0.2, retour + 0.45
        yield "suite", retour + 1.2, retour + 2.0


def lire(pixel, cadre, debut, fin):
    x0, x1, y0, y1 = cadre
    gauche = ceil(x0 + debut * (x1 - x0) / 70) - 2
    droite = floor(x0 + fin * (x1 - x0) / 70) + 2
    haut, bas = y0 + 16, y1 - 16  # exclure cadres et graduations
    points = {(x, y) for x in range(gauche-20, droite+21)
              for y in range(haut, bas+1) if pixel(x, y)}
    xs = {x for x, y in points if gauche <= x <= droite}
    if len(xs) != droite - gauche + 1:
        raise ValueError("Trait incomplet dans la fenêtre")
    ys = [y for x, y in points if x in xs]
    boites = marques(points, gauche, droite, haut, bas)
    centre, echelle = (y0 + y1)/2, 40000/(y1 - y0)
    return (gauche, droite, min(ys), max(ys),
            floor((centre - max(ys) - 2) * echelle), ceil((centre - min(ys) + 2) * echelle),
            " ".join("/".join(map(str, b)) for b in boites))


def extraire(pdf):
    if sha256(pdf.read_bytes()).hexdigest() != EMPREINTE:
        raise ValueError("Version de la publication inattendue")
    with TemporaryDirectory() as dossier:
        prefixe = Path(dossier) / "image"
        run(["pdfimages", "-f", "4", "-l", "6", str(pdf.resolve()), str(prefixe)], check=True)
        for figure, cadres in CADRES.items():
            pixel = masque(Path(f"{prefixe}-{figure-5:03d}.pbm"))
            for tube, cadre in enumerate(cadres, 1):
                for phase, debut, fin in fenetres(tube):
                    for dt in (-0.2, 0, 0.2):
                        yield figure, tube, phase, dt, *lire(pixel, cadre, debut+dt, fin+dt)


if __name__ == "__main__":
    sortie = csv.writer(sys.stdout, lineterminator="\n")
    sortie.writerow(ENTETE)
    sortie.writerows(extraire(Path(sys.argv[1])))
