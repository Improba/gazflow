"""Contrôler la trace, les délais et la chute incidente à l’entrée du tube."""
import csv
import importlib.util
import math
import os
from pathlib import Path
import sys

from preparer import BASE, CC, HERE

# Pour le développement hors de l'arborescence scientifique uniquement.
ROOT = Path(os.environ.get("BANC_E06", BASE))
spec = importlib.util.spec_from_file_location("comparaison50", ROOT / "comparer.py")
ref = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ref)

# Fig. 5, p. 1604. Diamètre en mm, ordonnées en pixels à Y=0, puis Y=5,5.
MARKS = {0.07: (7.4, 462, 453), 0.40: (17.4, 195, 188)}


def front(diameter, cc):
    """Saut relatif à t=0+ juste en amont de la contraction, col sonique."""
    beta = cc * (diameter / 27.6)**2
    ref.require(0 < cc <= 1 and 0 < diameter <= 27.6, "section")
    low, high = 0.0, 1.0
    for _ in range(56):
        m = (low + high) / 2
        if m * (6 / (5 + m*m))**3 < beta:
            low = m
        else:
            high = m
    static = (5 / (5 + low))**7
    total = 591 * static * (1 + low*low/5)**3.5
    ref.require(total >= 101 * 1.2**3.5, "col non sonique")
    return 1 - static


def ordinate(y):
    """Chute Δp/p0 sur l'échelle logarithmique au bord gauche."""
    ref.require(86 <= y <= 806, "hors cadre")
    return 0.5 * 10**(-(y - 86) / 360)


def interval(n, radius=12):
    _, a, b = MARKS[n]
    ref.require(radius >= 0, "rayon")
    return ordinate(max(a, b) + radius), ordinate(min(a, b) - radius)


def read(path):
    with (ROOT / "trace.csv").open() as base, Path(path).open() as stream:
        rows = csv.DictReader(stream)
        ref.require(rows.fieldnames == ["Cc", *next(csv.reader(base))], "colonnes")
        data = []
        for raw in rows:
            ref.require(None not in raw and None not in raw.values(), "ligne incomplète")
            row = {k: float(v) for k, v in raw.items()}
            ref.require(row["Cc"] == CC, "contraction")
            data.append(row)
    result = ref.validate(data)
    for row in result.values():
        hits = [row[f"t{i}_s"] for i in range(3, 7)]
        ref.require(min(hits) > 0 or row["t_s"] == 12, "arrêt prématuré")
    return result


def changes(base, variant):
    """Séparer le témoin et les branches pour chaque groupe d’ouvertures."""
    for small, arms in ((True, False), (True, True), (False, False), (False, True)):
        cases = [(n, y, s, r, times) for n, y, s, r, times in ref.compare(variant)
                 if (n == 0.07) == small and (y > 0) == arms]
        better = inside = missing = unstable = 0
        differences = [[], []]
        for n, y, s, target, times in cases:
            a, b, d = times
            missing += d < 0
            inside += ref.verdict(target, d) == "dans la plage"
            unstable += ref.verdict(target, b) != ref.verdict(target, d)
            old = base[n, y, 880][f"t{s}_s"]
            better += min(d, old) > 0 and abs(d - target) < abs(old - target)
            for diffs, left, right in zip(differences, (a, b), (b, d)):
                if min(left, right) > 0:
                    diffs.append(abs(left - right))
        yield (small, arms, len(cases), better, inside, missing, unstable,
               *(max(vals, default=None) for vals in differences))


def report(path):
    variant = read(path)
    ref.report(variant)
    print("petit, bras, cas, plus proches, dans la plage, absents, décisions modifiées"
          " entre 440 et 880, écarts de grille maximaux (s)")
    for row in changes(ref.read(ROOT / "trace.csv"), variant):
        print(*row)
    print("N    chute relative lue (enveloppe), frontière à 0,80 et à 0,62")
    for n, (diameter, _, _) in MARKS.items():
        low, high = interval(n)
        print(f"{n:.2f} [{low:.5f}, {high:.5f}]",
              *(f"{front(diameter, cc):.5f}" for cc in (0.8, CC)))


if __name__ == "__main__":
    report(sys.argv[1] if len(sys.argv) > 1 else HERE / "contraction.csv")
