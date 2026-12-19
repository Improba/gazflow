"""Rejoue puis relit la recette R23 sans importer le modèle E08."""

import argparse
from hashlib import sha256
import json
from math import ulp
from pathlib import Path
from shutil import copyfile
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
CLI = HERE.parents[3] / "scripts/hydrates-e08/equilibrium.py"
CASES = HERE / "cases.json"
COMPARISON = HERE / "comparison.json"
SEALED = {
    CASES: "146b30f459c31efb092b296856ec996f2c719e3716463fd4e797170d78135be0",
    COMPARISON: "193f0ea8f478ea94b9a80d81a3685988a493788c2e36805c2e02539b0904b037",
}
DATASET = "dataset_jsons.json"
REFERENCES = "references_jsons.json"
# Empreinte de la copie des notices scellées augmentée d'un seul saut de ligne LF.
ALTERED_REFERENCES = "f458bca511475843fba69e8d2f50e16c86b478ae53ff0153940f054d0dbc0f7b"
SCHEMA = "gazflow-r23-cli/v1"
OUTCOMES = {
    "01_cold": ("condensation_possible", "possible", None),
    "02_near_boundary": ("condensation_possible", "indeterminate", "hydrate_boundary_overlap"),
    "03_warm": ("above_dew_point", "above_boundary", None),
    "04_conflict": ("indeterminate", "indeterminate", "conflicting_reference"),
    "05_missing_humidity": ("indeterminate", "indeterminate", "missing_humidity"),
}
UNAVAILABLE = {"free_water": "indeterminate", "hydrate": "indeterminate", "reason": "model_unavailable"}


def need(condition, reason):
    if not condition:
        raise ValueError(reason)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        need(key not in result, f"Champ JSON répété, {key}")
        result[key] = value
    return result


def json_object(raw):
    result = json.loads(raw, object_pairs_hook=unique_fields)
    need(isinstance(result, dict), "Objet JSON attendu")
    return result


def contract():
    hashes = {path.name: digest(path) for path in (CLI, CASES, COMPARISON)}
    for path, seal in SEALED.items():
        need(hashes[path.name] == seal, f"Entrée scellée modifiée, {path.name}")
    return hashes, json_object(COMPARISON.read_bytes())


def fingerprints(cache):
    return {name: digest(cache / name) if (cache / name).is_file() else None
            for name in (DATASET, REFERENCES)}


def observe(folder):
    result = subprocess.run([sys.executable, "-B", str(CLI), "--cache", "cache", "--cases", str(CASES)],
                            cwd=folder, capture_output=True, text=True, timeout=30, check=False)
    return dict(status=result.returncode, stdout=result.stdout, stderr=result.stderr,
                cache_sha256=fingerprints(folder / "cache"))


def replay(source):
    hashes, comparison = contract()
    before = fingerprints(source)
    need(before == comparison["source_sha256"], "Les deux archives d’origine scellées sont requises")
    with TemporaryDirectory(prefix="gazflow-r23-") as temp:
        folder = Path(temp)
        cache = folder / "cache"
        cache.mkdir()
        for name in before:
            copyfile(source / name, cache / name)
        valid = observe(folder)
        dataset = cache / DATASET
        dataset.rename(folder / DATASET)
        missing = observe(folder)
        (folder / DATASET).rename(dataset)
        with (cache / REFERENCES).open("ab") as copied:
            copied.write(b"\n")
        altered = observe(folder)
        copyfile(source / REFERENCES, cache / REFERENCES)
        reopened = observe(folder)
    return dict(schema=SCHEMA, input_sha256=hashes, source_before_sha256=before,
                source_after_sha256=fingerprints(source),
                runs=dict(valid=valid, missing=missing, altered=altered, reopened=reopened))


def same_float(value, expected):
    # Un seul pas de représentation binaire, sans modifier les seuils E08.
    return type(value) in (float, int) and abs(value - expected) <= ulp(expected)


def valid_diagnostics(diagnostics):
    need(diagnostics.keys() == OUTCOMES.keys(), "La CLI doit restituer les cinq états")
    # Lignes 9 et 10 de la série 569. L'interpolation est à 5 500 kPa.
    estimate = 280.16 + 196 * 0.96 / 518
    for name, (water, hydrate, reason) in OUTCOMES.items():
        expected = dict(free_water=water, hydrate=hydrate)
        if reason is not None:
            expected["reason"] = reason
        actual = dict(diagnostics[name])
        if name in ("01_cold", "02_near_boundary", "03_warm"):
            need(same_float(actual.pop("equilibrium_estimate_k"), estimate), f"Interpolation différente, {name}")
            bracket = actual.pop("equilibrium_bracket_k")
            need(len(bracket) == 2 and same_float(bracket[0], 280.14) and same_float(bracket[1], 281.14),
                 f"Encadrement différent, {name}")
            expected["baseline_rows"] = [9, 10]
        need(actual == expected, f"Diagnostic différent, {name}")


def check(evidence):
    hashes, comparison = contract()
    need(evidence["schema"] == SCHEMA and evidence["input_sha256"] == hashes, "Contrat du dossier différent")
    seals = comparison["source_sha256"]
    need(evidence["source_before_sha256"] == evidence["source_after_sha256"] == seals,
         "Empreinte des originaux différente")
    expected_cache = {"valid": seals, "missing": seals | {DATASET: None},
                      "altered": seals | {REFERENCES: ALTERED_REFERENCES}, "reopened": seals}
    runs = evidence["runs"]
    need(runs.keys() == expected_cache.keys(), "Les quatre ouvertures sont requises")
    statuses = {}
    for name, cache in expected_cache.items():
        run = runs[name]
        valid = name in ("valid", "reopened")
        need(type(run["status"]) is int and run["status"] == (0 if valid else 1) and not run["stderr"],
             f"Statut ou sortie d’erreur inattendus, {name}")
        statuses[name] = run["status"]
        need(run["cache_sha256"] == cache, f"Empreintes du cache différentes, {name}")
        output = json_object(run["stdout"])
        need(output.pop("cases_sha256") == hashes[CASES.name], f"Empreinte des états différente, {name}")
        diagnostics = output.pop("diagnostics")
        if valid:
            need(output == comparison, f"Comparaison scellée différente, {name}")
            valid_diagnostics(diagnostics)
        else:
            need(diagnostics == dict.fromkeys(OUTCOMES, UNAVAILABLE), f"Refus incomplet, {name}")
            need(set(output) == {"error"}, f"Comparaison publiée avec un cache invalide, {name}")
            error = output["error"]
            if name == "missing":
                need(error.startswith("[Errno 2]") and DATASET in error, "Refus d’absence différent")
            else:
                need(error == f"{REFERENCES}: SHA-256 mismatch", "Refus d’intégrité différent")
    need(runs["valid"]["stdout"] == runs["reopened"]["stdout"], "La réouverture ne reproduit pas la sortie initiale")
    return dict(passed=True, statuses=statuses, states=len(OUTCOMES), original_sha256=seals)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    modes.add_parser("replay").add_argument("cache", type=Path)
    modes.add_parser("check").add_argument("evidence", type=Path)
    args = parser.parse_args()
    try:
        result = replay(args.cache) if args.mode == "replay" else check(json_object(args.evidence.read_bytes()))
    except (ValueError, KeyError, TypeError, AttributeError, OSError, subprocess.SubprocessError) as error:
        print(json.dumps(dict(passed=False, error=str(error)), ensure_ascii=False))
        return 1
    print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
