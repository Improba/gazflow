"""Lecture des figures 3 et 4 de Torregrosa et al. (2017), CC BY 4.0."""

import csv
import hashlib
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

PDF_SHA256 = "ae35da80379505ac02df8fc347997e8a6bfb96fa853a79c85069972c9bdc20e1"

# Panneau, image, abscisses 70 et 110 ms, ordonnée zéro. Origine en haut à gauche.
PANNEAUX = (
    ("T1", 0, 71, 650, 276),
    ("T3", 0, 737, 1316, 276),
    ("Y1", 1, 71, 650, 276),
    ("Y2", 1, 738, 1317, 276),
    ("Y3", 2, 406, 985, 279),
)
ENTETE = ("essai", "x", "incident_y", "reflechi_y", "transmis_a_y", "transmis_b_y")


def couleur(r, v, b):
    """Sépare les tracés colorés et écarte les nuances de gris."""
    if b - v > 30 and v - r > 30:
        return 0
    if r - max(v, b) > 60:
        return 1
    if v - r > 25 and r - b > 25:
        return 2
    if b - v > 35 and r - v > 15 and b > r:
        return 3
    return None


def images(pdf):
    if hashlib.sha256(pdf.read_bytes()).hexdigest() != PDF_SHA256:
        raise ValueError("Édition différente, contrôler les figures et les axes")
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["pdfimages", "-f", "5", "-l", "5", pdf, tmp + "/fig"], check=True)
        for i, taille in enumerate((b"1335 431", b"1336 434", b"1336 434")):
            fichier = Path(tmp) / f"fig-{i:03}.ppm"
            typ, dimensions, blanc, pixels = fichier.read_bytes().split(b"\n", 3)
            if (typ, dimensions, blanc) != (b"P6", taille, b"255"):
                raise ValueError("Format PPM ou dimensions inattendues")
            yield int(taille.split()[0]), pixels


def extraire(pdf, sortie):
    rasters = list(images(pdf))
    lignes = csv.writer(sortie, lineterminator="\n")
    lignes.writerow(ENTETE)
    for essai, i, gauche, droite, zero in PANNEAUX:
        largeur, pixels = rasters[i]
        for x in range(gauche, droite):
            t = 70 + 40 * (x - gauche) / (droite - gauche)
            if 76 <= t <= 86:
                points = [[], [], [], []]
                for y in range(zero - 269, zero + 135):
                    j = 3 * (largeur * y + x)
                    canal = couleur(*pixels[j:j+3])
                    if canal is not None:
                        points[canal].append(y)
                lignes.writerow([essai, x] + [
                    f"{statistics.median(p):g}" if p else "" for p in points
                ])


if __name__ == "__main__":
    extraire(Path(sys.argv[1]), sys.stdout)
