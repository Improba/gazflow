"""Premier mode sans pertes des deux réseaux de Yoshioka et Morikawa (1976)."""

from math import atan, cos, exp, pi, sin, sqrt

# Figure 9, coordonnées locales du cadrage documenté, en pixels.
# Multiplicateur de longueur du bras 2, capteur, repères x séparés de
# trois divisions, barre de 100 mmCE (y), (x du creux, y creux, y crête).
LECTURES = (
    (1, 2, (138, 426), (65, 180), ((321, 249, 118), (412, 251, 150), (504, 247, 175))),
    (1, 3, (134, 422), (263, 377), ((320, 445, 311), (410, 445, 346), (503, 445, 370))),
    (2, 2, (821, 1112), (89, 207), ((879, 286, 79), (999, 275, 121), (1117, 277, 170))),
    (2, 3, (818, 1109), (285, 411), ((888, 462, 317), (1003, 474, 354), (1116, 472, 398))),
)


def mode(m, voie, c=343):
    """Période en ms et excursion crête-creux en mm de colonne d'eau."""
    if m not in (1, 2) or voie not in (2, 3):
        raise ValueError("Géométrie inconnue")
    theta = atan(1 / sqrt(2)) if m == 1 else atan(sqrt(2 - sqrt(3)))
    periode = 2 * pi * 150 / (c * theta)
    # Intégrales de la forme propre phi et de son carré, en unités de L.
    s = (1 - cos(theta)) / (theta * sin(theta))
    q = (0.5 - sin(2 * theta) / (4 * theta)) / sin(theta)**2
    for d in (m, 1):
        s += sin(d * theta) / (theta * cos(d * theta))
        q += (d / 2 + sin(2 * d * theta) / (4 * theta)) / cos(d * theta)**2
    phi_fond = 1 / cos((m if voie == 2 else 1) * theta)
    return periode, 200 * s / q * phi_fond


def lire(grille, barre, points):
    """Centre et bornes de sensibilité, distinctes d'une incertitude de mesure."""
    largeur = grille[1] - grille[0]
    hauteur = barre[1] - barre[0]
    dx = points[2][0] - points[0][0]
    dy = [creux - crete for _, creux, crete in points]
    for sens in (-1, 0, 1):
        t = 15 * (dx + 10 * sens) / (2 * (largeur - 4 * sens))
        p = [100 * (y + 10 * sens) / (hauteur - 4 * sens) for y in dy]
        ratio = (dy[-1] + 10 * sens) / (dy[0] - 10 * sens)
        yield t, p, ratio


def paroi(periode, gamma=1.4, nu=15e-6, pr=0.71):
    """Période corrigée et rapport d'amplitudes à deux périodes."""
    omega = 2000 * pi / periode
    epsilon = sqrt(2 * nu / omega) / 0.005 * (1 + (gamma - 1) / sqrt(pr))
    return periode * (1 + epsilon), exp(-4 * pi * epsilon)


if __name__ == "__main__":
    for m, voie, *reperes in LECTURES:
        t, p = mode(m, voie)
        print(f"Réseau {m}, P{voie} | T (ms), crête-creux (mmCE), rapport à deux périodes")
        for duree, pressions, ratio in lire(*reperes):
            print(f"{duree:.3f}", [round(v, 1) for v in pressions], f"{ratio:.3f}")
        print(f"Sans pertes {t:.3f} {p:.1f} 1, T à 330 et 355 m/s",
              [round(mode(m, voie, c)[0], 3) for c in (330, 355)])
        for gamma in (1, 1.4):
            print(f"Paroi γ = {gamma}", [round(v, 3) for v in paroi(t, gamma)])
