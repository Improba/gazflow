"""Classement des deux prévisions, avant le calcul des réalisations."""
import json
from pathlib import Path
import sys

from mesures50 import SHA, SPEC
from choix import COMBINED_SHA, choose, compare


def decision(folder):
    result = choose(folder)
    if result["protocol_sha256"] != SPEC["forecast_sha256"] or SPEC["forecast_sha256"] != COMBINED_SHA:
        raise ValueError("prévision de F attendue")
    runs = result["forecast"]
    result["rankings"] = [compare(runs["hold"], runs["quarter"], premium)
                          for premium in SPEC["premium_eur_kg"]]
    result["decision_protocol_sha256"] = SHA
    return result


if __name__ == "__main__":
    print(json.dumps(decision(Path(sys.argv[1])), indent=2, allow_nan=False))
