"""Comparer deux trajectoires D14 sur une grille exacte, sans interpolation."""
import argparse
import json
from pathlib import Path

from extrema import P, Q, M, DAY, HOUR, finite, unique


def grid(rows, interval, fixed_step=None):
    if interval not in (150, HOUR):
        raise ValueError("Grille de comparaison inconnue")
    result, ids = {}, {}
    previous = 0
    for row in rows:
        t = row["time_s"]
        if not finite(t) or not previous < t <= DAY:
            raise ValueError("Dates absentes, non ordonnées ou dupliquées")
        if fixed_step is not None and t - previous != fixed_step:
            raise ValueError("Pas imposé non respecté")
        previous = t
        if t % interval:
            continue
        if not finite(row[M]) or row[M] <= 0:
            raise ValueError("Stock invalide")
        for field, size in ((P, 135), (Q, 170)):
            values = row[field]
            if (not isinstance(values, dict) or len(values) != size
                    or values.keys() != ids.setdefault(field, values.keys())
                    or any(not finite(x) or (field == P and x <= 0) for x in values.values())):
                raise ValueError(f"{field} invalide à {t} s")
        result[t] = row
    if list(result) != list(range(interval, DAY + 1, interval)):
        raise ValueError("Grille commune incomplète")
    return result


def compare(left, right, interval=HOUR, steps=(None, None)):
    a = grid(left, interval, steps[0])
    b = grid(right, interval, steps[1])
    maxima = {}
    for field in (P, Q, M):
        for t in a:
            x, y = a[t][field], b[t][field]
            if field == M:
                x, y = {None: x}, {None: y}
            if x.keys() != y.keys():
                raise ValueError("Identifiants différents entre les deux simulations")
            for point in x:
                error = abs(x[point] - y[point])
                if not finite(error):
                    raise ValueError("Écart non fini")
                if field not in maxima or error > maxima[field]["absolute"]:
                    maxima[field] = dict(absolute=error, point=point, time_s=t,
                                         left=x[point], right=y[point])
    start = a[interval][M] - b[interval][M]
    end = a[DAY][M] - b[DAY][M]
    return dict(maxima=maxima, first_kg=start, last_kg=end, change_gap_kg=end - start)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("left", type=Path)
    parser.add_argument("right", type=Path)
    parser.add_argument("--interval", type=int, choices=(150, HOUR), default=HOUR)
    parser.add_argument("--steps", type=float, nargs=2, default=(None, None))
    args = parser.parse_args()
    rows = (json.loads(path.read_bytes(), object_pairs_hook=unique) for path in (args.left, args.right))
    print(json.dumps(compare(*rows, args.interval, args.steps), indent=2))
