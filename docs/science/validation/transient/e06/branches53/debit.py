"""Contrôler la trace thermique et comparer les 24 lectures de 1988."""
import csv
import importlib.util
import math
import os
from pathlib import Path
import sys

from preparer import BASE, DIAGNOSTICS, HERE

ROOT = Path(os.environ.get("BANC_E06", BASE))
spec = importlib.util.spec_from_file_location("comparaison50", ROOT / "comparer.py")
ref = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ref)
require = ref.require
ADIABATIC = ref.read(ROOT / "trace.csv")
FIELDS = [*next(iter(ADIABATIC.values())), "chaleur_J", "tronc_J", *DIAGNOSTICS]


def bins(row, part):
    """Sommes en joules des contributions absolues, par classes de Reynolds."""
    return [row[f"{part}_Qabs_{regime}_J"] for regime in ("lam", "interp", "extrap", "turb")]


def check_heat(row, part, heat):
    magnitudes = bins(row, part)
    re, h = row[f"{part}_Re_max"], row[f"{part}_h_max_W_m2K"]
    require(min(magnitudes) >= 0 and abs(heat) <= sum(magnitudes) + 1e-7, "chaleur incohérente")
    if part == "bras" and row["Y_m"] == 0:
        require(re == h == heat == sum(magnitudes) == 0, "bras absents")
        return
    require(re > 0 and sum(magnitudes) > 0, "échange absent")
    for threshold, value in zip((2300, 3000, 10000), magnitudes[1:]):
        require(re >= threshold or value == 0, "classe de Reynolds impossible")
    # Les maxima de h et de Re ne coïncident pas nécessairement.
    # Les deux exposants encadrent h maximal par monotonie en Re.
    def bound(b):
        pr = 1004.5 * 1.802e-5 / 0.02476
        high = 0.023 * max(3000, re)**0.8 * pr**b
        weight = min(1, max(0, (re-2300) / 700))
        return (3.66 * (1-weight) + high * weight) * 0.02476 / 0.0276
    require(bound(0.4) - 1e-8 <= h <= bound(0.3) + 1e-8, "h maximal incompatible avec Re")


def validate(rows):
    results = {}
    for row in rows:
        key = row["N"], row["Y_m"], row["n"]
        require(key in ADIABATIC and key not in results, "cas inconnu ou doublon")
        require(all(map(math.isfinite, row.values())), "non fini")
        require(0 < row["CFL"] <= 0.5 and 0 < row["sonique_s"] <= row["t_s"] <= 12, "domaine")
        require(min(row[k] for k in ("m_kg", "rejet_kg", "E_J", "rejet_J")) > 0, "stocks et rejets")
        require(all(0 <= x <= 1e-9 for x in ref.balance(row)), "bilan")
        for i in range(3, 7):
            t = row[f"t{i}_s"]
            require((t == -1 and row["t_s"] == 12) or 0 < t <= row["t_s"], "date impossible")
        check_heat(row, "tronc", row["tronc_J"])
        check_heat(row, "bras", row["chaleur_J"] - row["tronc_J"])
        results[key] = row
    require(results.keys() == ADIABATIC.keys(), "campagne incomplète")
    return results


def read(path):
    with Path(path).open() as stream:
        rows = csv.DictReader(stream)
        require(rows.fieldnames == FIELDS, "colonnes")
        data = []
        for raw in rows:
            require(None not in raw and None not in raw.values(), "ligne incomplète")
            data.append({k: float(v) for k, v in raw.items()})
    return validate(data)


def report(rows):
    ref.report(rows)
    print("Derniers écarts de grille supérieurs à 0,05 s (N, Y, prise, écart en s)")
    for n, y, sensor, _, (_, b, c) in ref.compare(rows):
        if min(b, c) > 0 and abs(c-b) > 0.05:
            print(n, y, sensor, f"{abs(c-b):.8f}")
    print("CFL maximal", max(row["CFL"] for row in rows.values()))
    print("bras, petit orifice, effectif, améliorés, dans la plage, erreur moyenne,"
          " écarts de grille maximaux et changements de décision")
    if all(min(times) > 0 for *_, times in ref.compare(rows)):
        for summary in ref.sensitivity(ADIABATIC, rows):
            print(*summary)
    else:
        print("Passage manquant, comparaison des erreurs incomplète")
    print("N Y partie chaleur signée (J) h max (W/m²/K) Re max puis % de chaleur absolue"
          " par classe de Reynolds croissante, grille fine")
    for (n, y, grid), row in rows.items():
        if grid != 880:
            continue
        for part in ("tronc", "bras"):
            values = bins(row, part)
            if sum(values):
                heat = row["tronc_J"] if part == "tronc" else row["chaleur_J"] - row["tronc_J"]
                print(f"{n:.2f} {y:.1f} {part:5s} {heat:8.1f} {row[part+'_h_max_W_m2K']:6.1f}"
                      f" {row[part+'_Re_max']:8.0f}", *(f"{100*q/sum(values):6.2f}" for q in values))


if __name__ == "__main__":
    report(read(sys.argv[1] if len(sys.argv) > 1 else HERE / "debit.csv"))
