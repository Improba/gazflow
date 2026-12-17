#!/usr/bin/env python3
"""Read only B14 rows from a Rust test log and print a Markdown decision table."""
import argparse
import json
import math
from pathlib import Path
import re
import sys

ACTIVE = {
    11: ("CS01_entry03_N01", "CS02_N04_N05"),
    40: ("compressorStation_4",),
    135: ("compressorStation_2",),
}
VARIANTS = {"nominal": "nominal", "peak": "pointe", "outage": "indisponibilité"}
OBSERVABLES = ("node_pressure_pa_abs", "element_inlet_flow_kg_s", "pipe_pressure_pa_abs",
               "pipe_flow_kg_s", "pipe_outlet_flow_kg_s", "linepack_kg")


def matrix(rows, sizes=tuple(ACTIVE)):
    expected = [(n, v) for n in sizes for v in VARIANTS]
    records = {}
    for row in rows:
        key = (row["size"], row["variant"])
        if key in records or key not in expected:
            raise ValueError(f"Cas inattendu ou dupliqué {key}")
        records[key] = row
    if missing := set(expected) - records.keys():
        raise ValueError(f"Cas absents {sorted(missing)}")
    for n in sizes:
        stamps = [records[n, v]["stamp"] for v in VARIANTS if "stamp" in records[n, v]]
        if (len({stamp["network_sha256"] for stamp in stamps}) > 1
                or len({stamp["boundaries_sha256"] for stamp in stamps}) != len(stamps)):
            raise ValueError(f"GasLib-{n}, réseau différent ou commandes dupliquées")
    return [records[key] for key in expected]


def finite(x):
    return type(x) in (float, int) and math.isfinite(x)


def reasons(row):
    if "error" in row:
        return [f"Préparation ou équilibre refusé ({row['error']})"]
    problems = []
    outcome = row["outcome"]
    if "error" in outcome:
        problems.append(f"Arrêt ({outcome['error']})")
    elif outcome["initial_equilibrium"] is not True:
        problems.append("État initial hors équilibre")
    balance = row["balance"]
    steps = balance["accepted_steps"]
    if (steps < 288 or balance["last_accepted_time_s"] != 86400
            or row["hours"] != list(range(1, 25))):
        problems.append("Journée incomplète")
    for key in OBSERVABLES:
        if balance["accepted"][key]["coverage"] != dict(complete=steps, partial=0, missing=0):
            problems.append(f"Couverture incomplète de {key}")
    nominal = ACTIVE[row["size"]]
    if row["size"] == 11 and row["variant"] == "outage":
        nominal = nominal[1:]
    for name in nominal:
        data = balance["stations"].get(name, {})
        if data.get("modes") != {"compression": steps}:
            problems.append(f"Compression non assurée sur {name}")
        margins = data.get("margins")
        if not margins or any(m["observed_steps"] != steps or m["violated_steps"] != 0
                              or not finite(m["min_si"]) for m in margins):
            problems.append(f"Limites violées ou absentes sur {name}")
    pressure = row["pressure_min_pa"]
    measured = [m for name, (m, _) in row["margins"].items() if name.endswith("_pa") and finite(m)]
    if not finite(pressure) or pressure < -1 or min(measured, default=None) != pressure:
        problems.append("Pression hors limites ou absente")
    for key, (margin, t) in row["margins"].items():
        if not finite(margin) or not finite(t) or margin < (-1 if key.endswith("_pa") else -1e-6):
            problems.append(f"{key} à {t} s ({margin})")
    for key, time in sorted(row["failures"].items(), key=lambda item: item[1]):
        problems.append(f"{key} dès {time} s")
    residual = row["residual_kg"]
    mass = balance["residual"]
    if (not finite(residual) or abs(residual) > 1e-7 or not finite(mass["signed_kg"])
            or abs(mass["signed_kg"] - residual) > 1e-12
            or not finite(mass["absolute_kg"]) or mass["absolute_kg"] < abs(mass["signed_kg"])
            or mass["coverage"] != dict(complete=steps, partial=0, missing=0)):
        problems.append("Bilan massique absent ou hors tolérance")
    initial, final, net = row["initial_kg"], row["final_kg"], row["boundary_kg"]
    if (not all(map(finite, (initial, final, net))) or min(initial, final) <= 0
            or abs(final - initial - net) > 1e-7 + 1e-10 * initial):
        problems.append("Écart de stock incompatible avec le flux intégré")
    digest = row.get("trace_sha256")
    if not isinstance(digest, str) or not re.fullmatch("[a-f0-9]{64}", digest):
        problems.append("Empreinte de trajectoire absente ou invalide")
    return problems


def read_log(path):
    with path.open(encoding="utf-8") as log:
        for line in log:
            if m := re.match(r"^(?:test active_day_matrix \.\.\. )?B14 (.*)$", line):
                yield json.loads(m.group(1))


def fmt(value):
    return f"{value:.9g}" if finite(value) else "n.d."


def report(rows):
    print("| Réseau | Étude | Fin (s) | Pas | Marge pression (Pa) | Stock initial (kg) "
          "| Dernier stock (kg) | Variation (kg) | Bilan signé (kg) | Somme absolue (kg) | Verdict |")
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|")
    notes = []
    for row in rows:
        case = f"GasLib-{row['size']}", VARIANTS[row["variant"]]
        issues = reasons(row)
        if issues:
            notes.append(f"* {' '.join(case)}. " + ". ".join(issues).replace("|", "/"))
        b = row.get("balance", {})
        initial, last = row.get("initial_kg"), row.get("final_kg")
        values = [b.get("last_accepted_time_s"), b.get("accepted_steps"),
                  row.get("pressure_min_pa"), initial, last,
                  last - initial if finite(initial) and finite(last) else None,
                  row.get("residual_kg"), b.get("residual", {}).get("absolute_kg")]
        print("|", " | ".join([*case, *map(fmt, values), "refusé" if issues else "conforme au banc"]), "|")
    print()
    print(*notes, sep="\n")
    return int(bool(notes))


def compare(first, second):
    def stable(row):
        return {key: value for key, value in row.items() if key != "elapsed_s"}

    for before, after in zip(first, second, strict=True):
        if stable(before) != stable(after):
            raise ValueError(f"Rejeu différent sur GasLib-{before['size']} ({before['variant']})")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--replay", type=Path)
    args = parser.parse_args()
    try:
        rows = matrix(read_log(args.log))
        status = report(rows)
        if args.replay:
            compare(rows, matrix(read_log(args.replay)))
            print("Rejeu identique sur les neuf cas, temps de calcul exclu.")
        return status
    except (ValueError, KeyError, TypeError, OSError, AttributeError) as err:
        print(f"Journal B14 invalide ({err})", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
