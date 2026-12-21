"""Deuxième passage sur la même rampe avec une date supplémentaire de contrôle du stock."""
import json
from pathlib import Path
import sys
import math


def target(rows):
    if not rows or any(not math.isfinite(r["linepack_kg"]) or not math.isfinite(r["time_s"])
                       or r["time_s"] <= (rows[i-1]["time_s"] if i else 0) for i, r in enumerate(rows)):
        raise ValueError("Grille de stock invalide")
    index = min(range(len(rows)), key=lambda i: rows[i]["linepack_kg"])
    if index == 0 or index + 1 == len(rows):
        raise ValueError("Le minimum doit être encadré")
    (x, left), (t, y), (z, right) = [
        (r["time_s"], r["linepack_kg"]) for r in rows[index-1:index+2]]
    if not (x < t < z and y < min(left, right)):
        raise ValueError("Creux non strict")
    u = (left-y)/(x-t)
    v = (right-y)/(z-t)
    a = (v-u)/(z-x)
    b = u + a*(t-x)
    time = round(t - b/(2*a))
    if not x < time < z or min(abs(r["time_s"] - time) for r in rows) < 15:
        raise ValueError("Instant insuffisamment séparé")
    return time


def cli_target(envelope):
    if (envelope.get("schema_version") != "gazflow-calculation-result/v1"
            or envelope.get("kind") != "transient"):
        raise ValueError("Résultat transitoire local attendu")
    result = envelope["result"]
    rows = result["accepted_steps"]
    summary = result["summary"]
    if (result["status"] != "converged" or not rows
            or len(rows) != result["accepted_step_count"]
            or len(rows) != summary["accepted_steps"]
            or rows[-1]["time_s"] != summary["requested_end_s"]
            or summary["accepted"]["linepack_kg"]["coverage"]["complete"] != len(rows)):
        raise ValueError("Recalculer la journée complète en conservant toutes les fins de pas")
    return target(rows)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Indiquer le résultat JSON local ou le répertoire runs de la campagne")
    root = Path(sys.argv[1])
    if root.is_file():
        try:
            print(json.dumps({"suggested_output_time_s": cli_target(json.loads(root.read_text()))}))
        except (ValueError, KeyError, TypeError, AttributeError, ArithmeticError) as error:
            sys.exit(f"Estimation indisponible, {error}")
    else:
        print(json.dumps({r: target(json.loads((root / r / "a1800-run1/samples.json").read_text()))
                          for r in ("r001", "r1", "r5", "r10")}, indent=2))
