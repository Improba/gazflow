"""Relit la preuve R17 à partir des positions calculées à la main."""

import argparse
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path


START = (0, "first", 0, 0, "a")
TEE = (2000, "first", 4000, 4000, "junction")
# À 3 400 s, x = 8 000 − (3 400 − 2 000) × 2, car la conduite est orientée
# de receiver vers junction. Le premier passage de 12 000 m est à 6 000 s.
LINE = (START, TEE, (3400, "second", 5200, 6800, None),
        (6000, "second", 0, 12000, "receiver"))
# Sans preuve de départ à 2 000 s dans le bon sens, le calcul s'arrête au té.
AMBIGUOUS = ({"status": "ambiguous", "candidates": ["branch", "second"]}, [], (START, TEE))
EXPECTED = {
    "linear": ({"status": "received"}, [], LINE),
    "ambiguous": AMBIGUOUS,
    "early_observation": AMBIGUOUS,
    "late_observation": AMBIGUOUS,
    "opposite_observation": AMBIGUOUS,
    "observed": ({"status": "received"}, [0], LINE),
    # Après la pause de 100 s, revenir de 25 × 2 m sur la conduite d'arrivée.
    "reversal_at_tee": ({"status": "horizon"}, [], (
        START, TEE, (2100, "first", 4000, 4000, "junction"),
        (2125, "first", 3950, 4050, None),
    )),
}
FIELDS = ("time_s", "pipe", "offset_m", "distance_m", "node")
NUMERIC_FIELDS = ("time_s", "offset_m", "distance_m")
CASES = Path(__file__).with_name("cases.json")


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"champ JSON répété, {key}")
        result[key] = value
    return result


def invalid_constant(text):
    raise ValueError(f"constante JSON invalide, {text}")


def read_report(path):
    return json.loads(path.read_bytes(), object_pairs_hook=unique_fields,
                      parse_constant=invalid_constant)


def check_track(track, reference):
    outcome, observations, positions = reference
    errors = []
    max_errors = {}
    if not isinstance(track, dict) or set(track) != {"outcome", "positions", "used_observations"}:
        return {"errors": ["trace manquante ou invalide"], "max_errors": max_errors}
    if track["outcome"] != outcome:
        errors.append("verdict ou candidats")
    used = track["used_observations"]
    if not isinstance(used, list) or any(type(index) is not int for index in used) or used != observations:
        errors.append("observations utilisées")
    recorded = track["positions"]
    if not isinstance(recorded, list):
        return {"errors": errors + ["positions invalides"], "max_errors": max_errors}
    if len(recorded) != len(positions):
        errors.append(f"couverture des positions, {len(recorded)}/{len(positions)}")
    for index, (actual, expected) in enumerate(zip(recorded, positions), start=1):
        if not isinstance(actual, dict) or set(actual) != set(FIELDS):
            errors.append(f"point {index}, structure invalide")
            continue
        for field, value in zip(FIELDS, expected, strict=True):
            got = actual[field]
            if field in NUMERIC_FIELDS:
                if not (type(got) is int or (type(got) is float and isfinite(got))):
                    errors.append(f"point {index}, {field} invalide")
                    continue
                max_errors[field] = max(max_errors.get(field, 0), abs(got - value))
            if got != value:
                errors.append(f"point {index}, {field} différent")
    return {"errors": errors, "max_errors": max_errors}


def verify(report, cases_bytes):
    fingerprint = sha256(cases_bytes).hexdigest()
    errors = []
    recorded = {}
    if not isinstance(report, dict):
        raise ValueError("le rapport doit être un objet JSON")
    if report.get("schema") != "gazflow-r17-report/v1" or report.get("model") != "prescribed_speed_only":
        errors.append("version ou domaine du rapport")
    if report.get("cases_sha256") != fingerprint:
        errors.append("empreinte des entrées")
    runs = report.get("runs")
    if not isinstance(runs, list):
        raise ValueError("liste des essais manquante ou invalide")
    for run in runs:
        if not isinstance(run, dict) or set(run) != {"case", "track"} or not isinstance(run["case"], str):
            errors.append("enregistrement d’essai invalide")
            continue
        case = run["case"]
        if case not in EXPECTED or case in recorded:
            errors.append(f"essai inconnu ou répété, {case}")
            continue
        recorded[case] = run["track"]
    cases = {case: check_track(recorded.get(case), reference) for case, reference in EXPECTED.items()}
    return {
        "passed": not errors and all(not case["errors"] for case in cases.values()),
        "cases_sha256": fingerprint,
        "errors": errors,
        "cases": cases,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    try:
        result = verify(read_report(args.report), CASES.read_bytes())
    except (OSError, ValueError) as error:
        print(json.dumps({"passed": False, "errors": [str(error)]}, ensure_ascii=False))
        return 2
    print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
