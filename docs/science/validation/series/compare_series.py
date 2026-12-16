"""Compare a predicted output on a frozen time grid without interpolation."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import re
from urllib.parse import urlsplit


UNITS = {"pressure_pa_abs": "Pa_abs", "mass_flow_kg_s": "kg/s", "linepack_kg": "kg"}
KINDS = ("constructed", "measurement", "independent_solver")


class InvalidSeries(ValueError):
    """Missing information or incompatible data. No scientific verdict is possible."""


def require(condition, why):
    if not condition:
        raise InvalidSeries(why)


def text(value):
    return isinstance(value, str) and bool(value.strip())


def digest(value, length=64):
    return text(value) and re.fullmatch(f"[0-9a-f]{{{length}}}", value)


def finite(value):
    try:
        return type(value) in (float, int) and math.isfinite(value)
    except OverflowError:
        return False


def check_data(series):
    require(isinstance(series, dict), "Objet série requis")
    for field in ("case_id", "object_id", "quantity"):
        require(text(series.get(field)), f"Champ manquant : {field}")
    require(digest(series.get("input_sha256")), "Empreinte des entrées incorrecte")
    require(series.get("role") == "predicted", "Seule une sortie non imposée peut être comparée")
    unit = UNITS.get(series["quantity"])
    require(unit and series.get("unit") == unit, "Grandeur ou unité incompatible")
    times, values = series.get("times_s"), series.get("values")
    require(isinstance(times, list) and isinstance(values, list) and times and len(times) == len(values),
            "Série vide ou incomplète")
    require(all(finite(t) and t >= 0 for t in times) and all(a < b for a, b in zip(times, times[1:])),
            "Instants non finis, négatifs ou désordonnés")
    require(all(finite(x) for x in values), "Valeur absente ou non finie")
    if series["quantity"] == "pressure_pa_abs":
        require(min(values) > 0, "Pression absolue non positive")
    elif series["quantity"] == "linepack_kg":
        require(min(values) >= 0, "Masse négative")


def check_reference(reference):
    check_data(reference)
    require(reference.get("kind") in KINDS, "Nature de référence inconnue")
    source = reference.get("source")
    require(isinstance(source, dict) and digest(source.get("sha256")), "Source ou empreinte absente")
    require(source["sha256"] != reference["input_sha256"], "Source identique aux entrées")
    for field in ("name", "version", "license", "method"):
        require(text(source.get(field)), f"Source incomplète : {field}")
    if reference["kind"] != "constructed" or source.get("url") is not None:
        require(text(source.get("url")), "URL publique absente")
        url = urlsplit(source["url"])
        require(url.scheme == "https" and url.hostname, "URL publique HTTPS requise")
    criteria = reference.get("criteria")
    require(isinstance(criteria, dict) and text(criteria.get("justification")), "Justification manquante")
    for field in ("absolute", "relative"):
        require(finite(criteria.get(field)) and criteria[field] >= 0, f"Tolérance incorrecte : {field}")
    require(finite(criteria.get("limit")), "Seuil de décision manquant ou non fini")


def compare(reference, observed):
    """Compare already decoded inputs. The file entry point also verifies source bytes."""
    check_reference(reference)
    check_data(observed)
    require(not {"source", "kind", "criteria"}.intersection(observed),
            "L’observation ne peut pas être un dossier de référence")
    require(digest(observed.get("engine_revision"), 40), "Révision du moteur incorrecte")
    for key in ("case_id", "input_sha256", "object_id", "quantity", "unit", "times_s"):
        require(reference[key] == observed[key], f"Séries non comparables : {key}")
    criteria = reference["criteria"]
    limit = criteria["limit"]
    errors = []
    outside = []
    inversions = []
    for t, expected, actual in zip(reference["times_s"], reference["values"], observed["values"], strict=True):
        # Same rule as gazflow-core/tests/validation/mod.rs::compare_values.
        tolerance = max(criteria["absolute"], criteria["relative"] * abs(expected))
        delta = actual - expected
        require(finite(delta) and finite(tolerance), "Écart ou tolérance non représentable")
        errors.append(delta)
        if abs(delta) > tolerance:
            outside.append(t)
        if (expected >= limit) != (actual >= limit):
            inversions.append(t)

    n = len(errors)
    absolute = sorted(map(abs, errors))
    return {
        "case_id": reference["case_id"], "object_id": reference["object_id"],
        "quantity": reference["quantity"], "unit": reference["unit"], "kind": reference["kind"],
        "engine_revision": observed["engine_revision"], "input_sha256": reference["input_sha256"],
        "source": reference["source"], "criteria": criteria, "n": n,
        "first_time_s": reference["times_s"][0], "last_time_s": reference["times_s"][-1],
        "bias": math.fsum(e / n for e in errors),
        "max_absolute_error": absolute[-1], "p95_absolute_error": absolute[math.ceil(0.95 * n) - 1],
        "worst_time_s": reference["times_s"][max(range(n), key=lambda i: abs(errors[i]))],
        "outside_tolerance": len(outside), "decision_mismatches": len(inversions),
        "first_outside_s": outside[0] if outside else None,
        "first_inversion_s": inversions[0] if inversions else None,
        "passed": not (outside or inversions),
        "physical_validation": "review_required" if reference["kind"] == "measurement" else "not_assessed",
    }


def file_hash(path):
    value = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


def check_files(reference_file, observed_file, source, inputs):
    def unique(pairs):
        obj = dict(pairs)
        require(len(obj) == len(pairs), "Clé JSON dupliquée")
        return obj

    ref, obs = reference_file.read_bytes(), observed_file.read_bytes()
    reference = json.loads(ref, object_pairs_hook=unique)
    check_reference(reference)
    require(file_hash(inputs) == reference["input_sha256"], "Entrées modifiées")
    require(file_hash(source) == reference["source"]["sha256"], "Source modifiée")
    result = compare(reference, json.loads(obs, object_pairs_hook=unique))
    return dict(result, reference_sha256=sha256(ref).hexdigest(), observed_sha256=sha256(obs).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for role in ("reference", "observed", "source", "inputs"):
        parser.add_argument(role, type=Path)
    args = parser.parse_args()
    try:
        result = check_files(args.reference, args.observed, args.source, args.inputs)
        print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    except (OSError, ValueError, OverflowError) as error:
        parser.exit(2, f"{error}\n")
    raise SystemExit(0 if result["passed"] else 1)
