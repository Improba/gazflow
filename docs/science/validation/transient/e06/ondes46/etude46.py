"""Comparaison E06 aux extrema de la figure 9. Sortie JSON sur stdout."""

import json
from pathlib import Path
from statistics import mean
import sys

from lignes import DUREE, LOIS, bilan, reponses

PRECEDENT = Path(__file__).resolve().parents[1] / "ondes45"
sys.path.insert(0, str(PRECEDENT))
import fonds
from moteur.analyser import arrondir, cycles

GRILLES = ((8192, 128), (16384, 128), (32768, 128), (32768, 160))


def mesures(reperes):
    lectures = list(fonds.lire(*reperes))
    return dict(periode_ms=[t for t, _, _ in lectures],
                rapport=[r for _, _, r in lectures], excursions_mmce=lectures[1][1])


def ecarts(a, b, pa, pb):
    """Pressions aux instants communs, puis différences absolues des métriques."""
    return dict(moyenne_pa=mean(abs(x - y) for x, y in zip(pa, pb, strict=True)),
                periode_ms=abs(a["periode_ms"] - b["periode_ms"]),
                rapport=abs(a["rapport"] - b["rapport"]))


def stable(ecart):
    return ecart["moyenne_pa"] < 1 and ecart["periode_ms"] < 0.05 and ecart["rapport"] < 0.01


def rapport(loi):
    traces = [reponses(loi, n, sigma) for n, sigma in GRILLES]
    for m, voie, *reperes in fonds.LECTURES:
        t = fonds.mode(m, voie)[0]
        pressions = [trace[m, voie] for trace in traces]
        series = [dict(n=n, sigma=sigma, **cycles(p, DUREE * 1000 / n, t, 3 - m))
                  for p, (n, sigma) in zip(pressions, GRILLES, strict=True)]
        lecture = mesures(reperes)
        principal = series[2]
        comparaisons = [ecarts(a, b, pa, pb[::b["n"] // a["n"]])
                        for a, b, pa, pb in zip(series, series[1:], pressions, pressions[1:])]
        yield dict(m=m, fond=voie, lecture=lecture, grilles=series, ecarts=comparaisons,
                   stable=all(map(stable, comparaisons[1:])),
                   dans_plage={k: lecture[k][0] <= principal[k] <= lecture[k][2]
                               for k in ("periode_ms", "rapport")},
                   avance=cycles(pressions[2], DUREE * 1000 / principal["n"], t, 2 - m))


def etude():
    bilans = [dict(m=m, loi=loi, **bilan(m, loi, f))
              for m in (1, 2) for loi in ("visqueux", "complet")
              for f in (1000 / fonds.mode(m, 2)[0], 1000, 5000)]
    return dict(bilans=bilans, voies={loi: list(rapport(loi)) for loi in LOIS})


if __name__ == "__main__":
    print(json.dumps(arrondir(etude()), indent=2, allow_nan=False))
