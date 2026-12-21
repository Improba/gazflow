#!/usr/bin/env python3
"""Prévision causale D03 et campagne chronologique ODRÉ."""

import argparse
import csv
from datetime import datetime
from pathlib import Path
import sys

import campaign
from model import HOUR, Observation, forecast


def history(path, issue):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        fields = {"debut_utc", "reception_utc", "mwh"}
        rows = csv.DictReader(stream)
        if set(rows.fieldnames or []) != fields or len(rows.fieldnames) != len(fields):
            raise ValueError(f"colonnes requises : {', '.join(sorted(fields))}")
        for row in rows:
            if None in row or None in row.values():
                raise ValueError(f"ligne CSV incomplète à la ligne {rows.line_num}")
            received = datetime.fromisoformat(row["reception_utc"])
            if received.utcoffset() is None:
                raise ValueError(f"fuseau de réception absent à la ligne {rows.line_num}")
            if received <= issue:
                yield Observation(datetime.fromisoformat(row["debut_utc"]), received, float(row["mwh"]))


def predict(path, issue):
    if issue.utcoffset() is None:
        raise ValueError("fuseau d'émission UTC requis")
    rows = list(history(path, issue))
    start = min((row.start for row in rows), default=issue)
    hours = int((issue - start) // HOUR)
    # Reconstituer le calage à partir de la première heure reçue. Le moteur
    # contrôle la disponibilité des observations à chaque émission rejouée.
    schedule = (issue - lag * HOUR for lag in range(hours, -1, -1)) if hours >= 0 else (issue,)
    last = None
    for last in forecast(rows, schedule):
        pass
    return {**campaign.serial(last), "fin_cible_utc": issue + HOUR}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    single = commands.add_parser("predict", help="émettre une prévision opérationnelle à une heure")
    single.add_argument("historique", type=Path, help="CSV debut_utc,reception_utc,mwh")
    single.add_argument("--issue", required=True, type=datetime.fromisoformat, help="émission ISO 8601 UTC")
    acquire = commands.add_parser("fetch", help="télécharger les trois exports publics de la réserve")
    acquire.add_argument("destination", type=Path)
    evaluate = commands.add_parser("evaluate", help="comparer le candidat et les références sur la réserve")
    evaluate.add_argument("historique", type=Path)
    evaluate.add_argument("intermediaire", type=Path)
    evaluate.add_argument("reserve", type=Path)
    evaluate.add_argument("sortie", type=Path)
    args = parser.parse_args(argv)
    try:
        if args.action == "predict":
            sys.stdout.write(campaign.json_line(predict(args.historique, args.issue)))
            return 0
        if args.action == "fetch":
            campaign.fetch(args.destination)
            return 0
        return campaign.run(args.historique, args.intermediaire, args.reserve, args.sortie)
    except (ValueError, KeyError, OSError) as exc:
        print(f"prévision D03 : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
