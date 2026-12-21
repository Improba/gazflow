#!/usr/bin/env python3
"""Projeter la réserve historique sur les couples opérateur et région du plan."""

import argparse
import csv
from pathlib import Path
import shutil

from campaign import PLAN, SPECS, digest, read_manifest


def project(source, destination):
    checksums = read_manifest(source / "source.sha256")
    for spec in SPECS:
        name = spec["file"]
        if digest(source / name) != checksums.get(name):
            raise ValueError(f"empreinte non conforme : {name}")
    destination.mkdir()
    entries = []
    for spec in SPECS:
        name = spec["file"]
        origin, output = source / name, destination / name
        if name != "regional.csv":
            shutil.copyfile(origin, output)
        else:
            targets = {**spec["targets"], **PLAN["trajectoires_regionales_additionnelles"]}
            members = {tuple(key) for keys in targets.values() for key in keys}
            with origin.open(encoding="utf-8-sig", newline="") as old, output.open("w", encoding="utf-8", newline="") as new:
                rows = csv.DictReader(old, delimiter=";")
                writer = csv.DictWriter(new, rows.fieldnames, delimiter=";", lineterminator="\n")
                writer.writeheader()
                for row in rows:
                    if (row["operateur"], row["code_region"]) in members:
                        writer.writerow(row)
        entries.append(f"{digest(output)}  {name}\n")
    (destination / "source.sha256").write_text("".join(entries), encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    project(args.source, args.destination)


if __name__ == "__main__":
    main()
