"""Lignes thermovisqueuses en variables p et U = rho*c*u, toutes deux en Pa."""

from cmath import cosh, exp, sinh, sqrt, tanh
from functools import lru_cache
from math import ceil, pi

L, RAYON, C = 0.15, 0.0025, 343.0
NU, PR, GAMMA = 15e-6, 0.71, 1.4
DUREE, ECHELON = 0.128, -980.665
LOIS = ("visqueux", "complet", "rampe")


def denominateur(q, facteur=1):
    """D = 4 + q / (6 + q / (8 + ...)), DLMF 10.33.1."""
    profondeur = facteur * (20 + ceil(9 * abs(q)**0.25))
    suite = 0j
    for k in range(profondeur, 2, -1):
        suite = q / (2 * k + suite)
    return 4 + suite


def diffusion(q, facteur=1):
    """2 I1(sqrt(q)) / (sqrt(q) I0(sqrt(q)))."""
    return 2 / (2 + q / denominateur(q, facteur))


def ligne(s, loi):
    """Z et Y réduits en m⁻¹, tels que p' = -ZU et U' = -Yp."""
    if loi == "ideal":
        return s / C, s / C
    if loi not in LOIS:
        raise ValueError("Loi inconnue")
    q = s * RAYON**2 / NU
    # Cancel q analytically near zero. For large |q| retain the direct form.
    if abs(q) <= 1:
        z = (2 * denominateur(q) + q) * NU / (C * RAYON**2)
    else:
        z = s / C / (1 - diffusion(q))
    fh = 0 if loi == "visqueux" else diffusion(q * PR)
    return z, s / C * (1 + (GAMMA - 1) * fh)


def reseau(m, g):
    """Pressions aux fonds et vitesse réduite au nœud multipliée par Z/g."""
    if m not in (1, 2):
        raise ValueError("Géométrie inconnue")
    a = g * L
    charge = tanh(m * a) + tanh(a)
    noeud = 1 / (cosh(a) + charge * sinh(a))
    return noeud / cosh(m * a), noeud / cosh(a), noeud * charge


def bilan(m, loi, frequence, n=512):
    """Puissances moyennes divisées par S/(2 rho c) sous excitation de 1 Pa."""
    if n < 2 or n % 2 or frequence <= 0 or loi not in LOIS:
        raise ValueError("Simpson exige un nombre pair de panneaux et le bilan des pertes "
                         "une fréquence positive avec dissipation")
    z, y = ligne(2j * pi * frequence, loi)
    g = sqrt(z * y)
    p2, p3, v = reseau(m, g)
    noeud = p3 * cosh(g * L)
    entree = (g / z * (noeud * sinh(g * L) + v * cosh(g * L))).real
    visqueux = thermique = 0.0
    # Intégration de Simpson, x mesuré depuis l'extrémité aval de chaque tube.
    for longueur, p0, v0 in ((L, noeud, v), (m * L, p2, 0), (L, p3, 0)):
        for i in range(n + 1):
            dx = longueur / n
            h = g * (i * dx)
            p = p0 * cosh(h) + v0 * sinh(h)
            u = g / z * (p0 * sinh(h) + v0 * cosh(h))
            poids = 1 if i in (0, n) else 4 if i % 2 else 2
            visqueux += z.real * abs(u)**2 * poids * dx / 3
            thermique += y.real * abs(p)**2 * poids * dx / 3
    return dict(hz=frequence, entree_pa2=entree, visqueux_pa2=visqueux,
                thermique_pa2=thermique, defaut_relatif=abs(entree-visqueux-thermique)/entree)


@lru_cache(maxsize=None)
def racines(n):
    return [exp(2j * pi * k / n) for k in range(n // 2)]


def synthese(a):
    """Somme de Fourier discrète à signe positif, sans division par N."""
    n = len(a)
    if n == 1:
        return a
    pairs = synthese(a[::2])
    impairs = [w * b for w, b in zip(racines(n), synthese(a[1::2]), strict=True)]
    return [a + b for a, b in zip(pairs, impairs)] + [a - b for a, b in zip(pairs, impairs)]


def reponses(loi, n, sigma=128):
    """Variations de pression aux quatre fonds en Pa, pas DUREE/n en s."""
    if n < 2 or n & (n - 1) or sigma <= 0:
        raise ValueError("Grille ou contour non valide")
    spectres = {m: [0j] * n for m in (1, 2)}
    for k in range(n // 2):  # Nyquist exclu
        s = sigma + 2j * pi * k / DUREE
        z, y = ligne(s, loi)
        g = sqrt(z * y)
        source = ECHELON / s * exp(-20 * (2 * k / n)**4)
        if loi == "rampe":
            source *= (1 - exp(-s * L / C)) / (s * L / C)
        for m, spectre in spectres.items():
            p2, p3, _ = reseau(m, g)
            a, b = p2 * source, p3 * source
            # Deux signaux réels dans une synthèse complexe par réseau.
            spectre[k] = a + 1j * b
            if k:
                spectre[-k] = a.conjugate() + 1j * b.conjugate()
    gain = [exp(sigma * i * DUREE / n).real / DUREE
            for i in range(1 + int(56 * L / C * n / DUREE))]
    courbes = {}
    for m, spectre in spectres.items():
        p = synthese(spectre)
        courbes[m, 2] = [a * b.real for a, b in zip(gain, p)]
        courbes[m, 3] = [a * b.imag for a, b in zip(gain, p)]
    return courbes
