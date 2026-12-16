#!/usr/bin/env python3
"""Reconstruit profils.csv sur stdout à partir des deux exports historiques ODRÉ."""

import argparse
import csv
from hashlib import sha256
import io
import json
from pathlib import Path
import sys

DAILY = "conso_journaliere_mwh_pcs_0degc"


def select_rows(directory, metadata, excluded, series):
    raw = (directory / metadata["export_fichier"]).read_bytes()
    if sha256(raw).hexdigest() != metadata["sha256"]:
        raise ValueError(f"{metadata['export_fichier']} : empreinte de l'export historique différente")
    reader = csv.DictReader(io.StringIO(raw.decode("utf-8-sig"), newline=""), delimiter=";")
    rows = list(reader)
    hours = [column for column in reader.fieldnames if column[0].isdigit()]
    if len(hours) != 24 or len(rows) != metadata["lignes"]:
        raise ValueError(f"{series} : cardinalité de l'export inattendue")
    candidates = [
        row for row in rows
        if row["date"].startswith("2025-") and row["operateur"] == metadata["operateur"]
        and row["statut"] == metadata["statut"]
    ]
    if len({row["date"] for row in candidates}) != len(candidates):
        raise ValueError(f"{series} : doublon de date")
    valid = [
        row for row in candidates
        if row["date"] not in excluded and all(row[column] for column in [*hours, DAILY])
    ]
    if (len(candidates), len(valid)) != (metadata["dates_distinctes_definitives_2025"], metadata["jours_retenus"]):
        raise ValueError(f"{series} : cardinalité du filtre inattendue")
    if series == "distribution":
        def daily(row):
            return float(row[DAILY])

        chosen = {"hiver": max(valid, key=daily), "ete": min(valid, key=daily)}
    else:
        def slope(row):
            return max(abs(float(row[b]) - float(row[a])) for a, b in zip(hours, hours[1:]))

        chosen = {"rampe": max(valid, key=slope)}
    return hours, chosen


def rebuild(directory, manifest):
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow([
        "cas", "serie", "operateur", "date_source", "colonne_horaire", "t_s",
        "energie_horaire_mwh_pcs", "total_jour_publie_mwh_pcs", "facteur",
    ])
    for name, metadata in manifest["sources"].items():
        hours, chosen = select_rows(directory, metadata, set(manifest["dates_exclues"]), name)
        for tag, row in chosen.items():
            if row["date"] != manifest["profils"][tag]["date_source"]:
                raise ValueError(f"{tag} : date sélectionnée différente ({row['date']})")
            total = sum(float(row[column]) for column in hours)
            for i, column in enumerate(hours):
                writer.writerow([
                    tag, name, metadata["operateur"], row["date"], column, 3600 * i,
                    row[column], row[DAILY], float(row[column]) * 24 / total,
                ])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exports", type=Path, help="Dossier contenant les deux exports CSV historiques")
    args = parser.parse_args()
    manifest = json.loads(Path(__file__).with_name("manifest.json").read_text(encoding="utf-8"))
    try:
        rebuild(args.exports, manifest)
    except (OSError, ValueError, KeyError) as exc:
        print(f"ODRÉ : {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
