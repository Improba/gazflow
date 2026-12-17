"""Reproduce the two sealed D05 replays in a private temporary directory."""
import argparse

from audit_losses import inspect
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
DOCS = HERE.parents[1] / "docs" / "testing"


def compare(expected, record):
    if set(expected["episodes"]) != set(record):
        raise ValueError("Familles d’incident manquantes ou inattendues")
    for kind, details in expected["episodes"].items():
        observed = record[kind]
        if (observed["runs"] != expected["scenarios"] or observed["frames"] != expected["slots"]
                or any(observed[key] != value for key, value in details.items())):
            raise ValueError(f"Indicateurs réservés différents pour {kind}")


def check_score(summary, path):
    payload = path.read_bytes()
    if sha256(payload).hexdigest() != summary["proof_sha256"]["holdout-score.json"]:
        raise ValueError("Empreinte du score différente")
    score = json.loads(payload)
    if score["gates"] != summary["gates"] or set(score["by_regime"]) != set(summary["by_regime"]):
        raise ValueError("Régimes ou critères modifiés")
    compare(summary["holdout"], score["total"])
    for regime, expected in summary["by_regime"].items():
        compare(expected, score["by_regime"][regime])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    protocol = DOCS / "incidents-d05-protocole.json"
    frozen = DOCS / "incidents-d05-empreintes.json"
    summary = json.loads((DOCS / "incidents-d05-resultats.json").read_bytes())
    with TemporaryDirectory(prefix="gazflow-d05-") as directory:
        root = Path(directory)
        case = root / "case"
        subprocess.run([sys.executable, "-B", HERE / "generate.py", protocol, case], check=True)
        if (case / "manifest.json").read_bytes() != frozen.read_bytes():
            raise ValueError("Empreintes des données réservées différentes")
        inputs = [case / "holdout-observations.json", case / "thresholds.json"]
        for name in ("holdout-diagnoses.json", "holdout-repeat.json"):
            with (root / name).open("xb") as output:
                subprocess.run([args.binary, "replay", *inputs], stdout=output, check=True)
            if sha256((root / name).read_bytes()).hexdigest() != summary["proof_sha256"][name]:
                raise ValueError("Empreinte du rejeu différente")
        if (root / "holdout-diagnoses.json").read_bytes() != (root / "holdout-repeat.json").read_bytes():
            raise ValueError("Résultats différents entre les deux exécutions")
        score = root / "holdout-score.json"
        subprocess.run([sys.executable, "-B", HERE / "score.py", protocol, case / "holdout-truth.json",
                        root / "holdout-diagnoses.json", score, "--holdout", frozen], check=True)
        check_score(summary, score)
        analysis = inspect(root, case)
        if analysis["désaccords_règle_archive"]:
            raise ValueError("Décisions de perte différentes du protocole")
        for event in analysis["pertes"]:
            print(event["rejeu"], event["catégorie"], event["première_localisation_unique"])
    print("D05 · Deux rejeux identiques, empreintes et indicateurs vérifiés par régime.")


if __name__ == "__main__":
    main()
