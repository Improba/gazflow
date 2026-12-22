"""Contrôle du rejeu et lecture des résultats expérimentaux, Python standard."""
import csv
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SIZES = (220, 440, 880)
OPENINGS = (0.07, 0.24, 0.40, 1)
LENGTHS = (0, 1.5, 5.5)
# Axe à gauche et à droite, ordonnées de 0 et 10 s à chaque extrémité.
AXES = {
    "7a": (170, 986, 894, 891, 94, 88),
    "7b": (168, 982, 2007, 2008, 1213, 1215),
    "8": (224, 1037, 939, 934, 134, 133),
}
BAND = 0.20


def require(ok, message):
    if not ok:
        raise ValueError(message)


def seconds(figure, x, y):
    left, right, low_l, low_r, high_l, high_r = AXES[figure]
    u = (x - left) / (right - left)
    low = low_l + u * (low_r - low_l)
    high = high_l + u * (high_r - high_l)
    require(0 <= u <= 1 and high <= y <= low, "hors cadre")
    return 10 * (low - y) / (low - high)


def observations(shift_px=0):
    result = {}
    with (HERE / "lectures.csv").open() as stream:
        for fig, opening, arm, tap, x, y in list(csv.reader(stream))[1:]:
            key = n, length, sensor = float(opening), float(arm), int(tap)
            frame = "8" if sensor == 6 else "7a" if n == 0.07 else "7b"
            require(fig == frame and key not in result, "figure ou doublon")
            result[key] = seconds(fig, int(x), int(y) + shift_px)
    expected = {(n, y, 6) for n in OPENINGS for y in LENGTHS}
    expected |= {(n, y, s) for n in (0.07, 0.4) for y in (0, 5.5) for s in (3, 4, 5)}
    require(set(result) == expected, "lectures incomplètes")
    return result


def balance(row):
    volume = math.pi * 0.0276**2 / 4 * (443.2 + 20 * row["Y_m"])
    mass = volume * 591000 / (287 * 288)
    energy = volume * 591000 / 0.4
    return (abs((row["m_kg"] + row["rejet_kg"]) / mass - 1),
            abs((row["E_J"] + row["rejet_J"] - row.get("chaleur_J", 0)) / energy - 1),
            row["defaut_m_bras"], row["defaut_E_bras"])


def validate(rows, h=0):
    results = {}
    for row in rows:
        key = row["N"], row["Y_m"], row["n"]
        require(key not in results and all(map(math.isfinite, row.values())), "doublon ou non fini")
        require(row.get("h_W_m2K", 0) == h and ("chaleur_J" in row) == bool(h),
                "hypothèse thermique")
        require(0 < row["CFL"] <= 0.5 and 0 < row["sonique_s"] <= row["t_s"] <= 12, "domaine")
        require(all(row[k] > 0 for k in ("m_kg", "rejet_kg", "E_J", "rejet_J")), "stocks et rejets")
        require(all(0 <= x <= 1e-9 for x in balance(row)), "bilan")
        for s in range(3, 7):
            t = row[f"t{s}_s"]
            require(t == -1 or 0 < t <= row["t_s"], "date impossible")
        results[key] = row
    expected = {(n, y, k) for n in OPENINGS for y in LENGTHS for k in SIZES}
    require(set(results) == expected, "campagne incomplète")
    return results


def read(path, h=0):
    with Path(path).open() as stream:
        return validate(({k: float(v) for k, v in r.items()} for r in csv.DictReader(stream)), h)


def compare(results):
    for (n, y, sensor), ref in observations().items():
        times = tuple(results[n, y, k][f"t{sensor}_s"] for k in SIZES)
        yield n, y, sensor, ref, times


def verdict(reference, time, band=BAND):
    if time < 0:
        return "absent"
    if abs(time - reference) <= band:
        return "dans la plage"
    return "tôt" if time < reference else "tard"


def report(results):
    print("N    Y    prise   lu    220    440    880   |Δ1|  |Δ2|   décision")
    for n, y, s, ref, times in compare(results):
        decisions = [verdict(ref, t) for t in times]
        diff = [f"{abs(a-b):5.3f}" if min(a, b) > 0 else "  n.d."
                for a, b in zip(times, times[1:])]
        change = "" if decisions[1] == decisions[2] else " (changement)"
        print(f"{n:.2f} {y:3.1f}    {s}   {ref:.3f}", *(f"{t:6.3f}" for t in times),
              *diff, decisions[-1] + change)
    obs = observations()
    print("N    retard lu et calculé en s au point 6 entre le témoin et Y = 5,5 m")
    for n in OPENINGS:
        ref = obs[n, 5.5, 6] - obs[n, 0, 6]
        times = [results[n, y, 880]["t6_s"] for y in (0, 5.5)]
        delta = times[1] - times[0]
        print(f"{n:.2f} {ref:.3f}", f"{delta:.3f}" if min(times) > 0 else "absent",
              "dans la plage" if min(times) > 0 and abs(ref-delta) <= 2*BAND else "échec")
    print("Maxima des défauts relatifs, m et E réseau puis m et E par bras")
    print(*(f"{max(d):.4g}" for d in zip(*(balance(r) for r in results.values()))))


def sensitivity(base, variant):
    for arm, small in ((False, True), (True, True), (False, False), (True, False)):
        subset = [(v, y, s, r, ts) for v, y, s, r, ts in compare(variant)
                  if (y > 0) == arm and (v == 0.07) == small]
        score = []
        for n, y, s, r, (a, b, d) in subset:
            require(min(a, b, d) > 0, "passage manquant")
            error = abs(d-r)
            before = abs(base[n, y, 880][f"t{s}_s"]-r)
            score.append((error < before, error <= BAND, error,
                          abs(a-b), abs(b-d), verdict(r, b) != verdict(r, d)))
        better, inside, errors, first, last, changed = zip(*score)
        yield (arm, small, len(subset), sum(better), sum(inside), sum(errors)/len(errors),
               max(first), max(last), sum(changed))


if __name__ == "__main__":
    h = int(sys.argv[2]) if len(sys.argv) > 2 else 0
    data = read(sys.argv[1] if len(sys.argv) > 1 else HERE / "trace.csv", h)
    report(data)
    if h:
        print("bras, petit orifice, effectif, améliorés, dans la plage, erreur moyenne,"
              " écarts de grille maximaux et changements de décision")
        for summary in sensitivity(read(HERE / "trace.csv"), data):
            print(*summary)
