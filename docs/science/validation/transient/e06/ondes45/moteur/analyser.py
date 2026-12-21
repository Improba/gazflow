"""Rejeu E06 des deux essais en air. Entrée CSV du moteur sur stdin."""

import csv
import json
import math
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import fonds

ENTETE = "m,n,step,p2_pa_abs,p3_pa_abs,max_mach,balance_over_stock".split(",")
GRILLES = (8, 16, 32)


def lire(f):
    lecteur = csv.reader(f)
    if next(lecteur) != ENTETE:
        raise ValueError("En-tête inattendu")
    series = {}
    for m in (1, 2):
        for n in GRILLES:
            courbes = [[], [], [], []]
            for i in range(28 * n + 1):
                ligne = next(lecteur, [])
                if len(ligne) != 7 or tuple(map(int, ligne[:3])) != (m, n, i):
                    raise ValueError(f"Trace incomplète ou désordonnée en {(m, n, i)}")
                p2, p3, mach, bilan = valeurs = list(map(float, ligne[3:]))
                if not all(map(math.isfinite, valeurs)) or min(p2, p3) <= 0 or mach < 0:
                    raise ValueError(f"Trace invalide en {(m, n, i)}")
                if i == 0 and max(abs(p - 102305.665) for p in (p2, p3)) > 1e-3:
                    raise ValueError("Pression initiale inattendue")
                for courbe, v in zip(courbes, valeurs):
                    courbe.append(v)
            series[m, n] = courbes
    if next(lecteur, None) is not None:
        raise ValueError("Lignes en trop")
    return series


def cycles(pression, pas, periode, debut):
    """Repère les extrema bruts. Un éventuel ex æquo donne le premier temps."""
    bords = []
    creux = []
    excursions = []
    for n in range(debut, debut + 3):
        indices = []
        for phase, selection in ((n, max), (n + 0.5, min)):
            lo = max(0, math.ceil((phase - 0.25) * periode / pas))
            hi = math.floor((phase + 0.25) * periode / pas)
            if hi >= len(pression):
                raise ValueError("Fenêtre incomplète")
            i = selection(range(lo, hi + 1), key=pression.__getitem__)
            if i in (lo, hi):
                bords.append(phase)
            indices.append(i)
        haut, bas = indices
        creux.append(bas * pas)
        excursions.append((pression[haut] - pression[bas]) / 9.80665)
    if min(excursions) <= 0:
        raise ValueError("Excursion indéfinie")
    return {
        "periode_ms": (creux[-1] - creux[0]) / 2,
        "creux_ms": creux,
        "excursions_mmce": excursions,
        "rapport": excursions[-1] / excursions[0],
        "bords": bords,
    }


def rapport(series):
    for m, voie, *points in fonds.LECTURES:
        t, _, ratio = list(fonds.lire(*points))[1]
        periode = fonds.mode(m, voie)[0]
        for n in GRILLES:
            p2, p3, mach, bilan = series[m, n]
            p = p2 if voie == 2 else p3
            pas = 300 / (343 * n)
            selection = cycles(p, pas, periode, 3 - m)
            avance = cycles(p, pas, periode, 2 - m)
            ecart = None
            if (m, 2*n) in series:
                fin = series[m, 2*n][voie-2]
                ecart = statistics.mean(abs(x - y) for x, y in zip(p, fin[::2], strict=True))
            yield {
                "m": m, "fond": voie, "N": n,
                "mach_max": max(mach), "bilan_max_sur_stock": max(map(abs, bilan)),
                "ecart_moyen_absolu_vers_2N_pa": ecart,
                **selection,
                "ecart_periode_ms": selection["periode_ms"] - t,
                "ecart_rapport": selection["rapport"] - ratio,
                "avance": avance,
            }


def arrondir(v):
    if isinstance(v, dict):
        return {k: arrondir(x) for k, x in v.items()}
    if isinstance(v, list):
        return [arrondir(x) for x in v]
    if isinstance(v, float):
        return float(f"{v:.6g}")
    return v


if __name__ == "__main__":
    print(json.dumps(arrondir(list(rapport(lire(sys.stdin)))), indent=2, allow_nan=False))
