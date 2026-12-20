"""Project public workbook data to a chronological fixture with a masked tail."""

import argparse
import hashlib
import json
from math import isfinite
from pathlib import Path
import xml.etree.ElementTree as ET
from zipfile import ZipFile


N = 4332
FIT = 2599
DEV = 3465
TARGET = 1
PEERS = (4, 5, 6)
SOURCE_HASH = "7f699767a934ed7bb1af3f7386bc4ce01dbcf73b543d3c1d9a681535fc1e2d62"
PRESSURE_HASH = "1f5d95419953819f341e64172753c07b038e00adb9695286cd60a0a43e991ee3"
NS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, data):
    path.write_text(json.dumps(data, sort_keys=True, indent=2, allow_nan=False) + "\n")


def worksheet(path, project=lambda index, row: range(7)):
    with ZipFile(path) as workbook:
        raw = workbook.read("xl/worksheets/sheet1.xml")
    root = ET.fromstring(raw)
    cells = root.find(f"{NS}sheetData").findall(f"{NS}row")
    if len(cells) != N + 1:
        raise ValueError(f"Nombre de lignes inattendu dans {path}")
    for index, row in enumerate(cells, start=1):
        if row.attrib["r"] != str(index):
            raise ValueError(f"Rang manquant à {index}")
        values = row.findall(f"{NS}c")
        if [cell.attrib["r"] for cell in values] != [f"{letter}{index}" for letter in "ABCDEFG"]:
            raise ValueError(f"Colonnes inattendues au rang {index}")
        if any(cell.get("t", "n") != "n" or cell.find(f"{NS}f") is not None for cell in values):
            raise ValueError(f"Type inattendu au rang {index}")
        columns = range(7) if index == 1 else project(index - 1, values)
        result = [float(values[column].findtext(f"{NS}v")) for column in columns]
        if not all(map(isfinite, result)):
            raise ValueError(f"Valeur non finie au rang {index}")
        if index == 1:
            if result != list(range(1, 8)):
                raise ValueError("En-tête inattendu")
            continue
        yield result


def project_fixture(path):
    def columns(index, _row):
        if index <= DEV:
            return (*PEERS, TARGET)
        return PEERS

    return {
        "fit_rows": FIT,
        "development_rows": DEV,
        "rows": list(worksheet(path, columns)),
        "source_sha256": SOURCE_HASH,
    }


def verify_run(folder, entries):
    for filename, expected in entries.items():
        if digest(folder / filename) != expected:
            raise ValueError(f"Empreinte invalide pour {filename}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", choices=("mask", "reveal"))
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    flow = Path("preair_G.xlsx")
    pressure = Path("preair_P.xlsx")
    if (digest(flow), digest(pressure)) != (SOURCE_HASH, PRESSURE_HASH):
        raise ValueError("Les octets des classeurs diffèrent de la version réservée")
    if args.stage == "mask":
        args.folder.mkdir()
        write(args.folder / "observations.json", project_fixture(flow))
        return
    seal = json.loads((args.folder / "predictions.sha256.json").read_text())
    if set(seal) != {"observations.json", "predictions.json"}:
        raise ValueError("Le scellement doit couvrir les observations et les prédictions")
    verify_run(args.folder, seal)
    all_rows = list(worksheet(flow))
    write(args.folder / "truth.json", [row[TARGET] for row in all_rows[DEV:]])
    write(args.folder / "balance-raw.json", [sum(row) for row in all_rows])
    write(args.folder / "source-audit.json", {
        "flow_rows": len(all_rows),
        "pressure_rows": sum(1 for _ in worksheet(pressure)),
        "same_header": True,
        "embedded_timestamps": False,
        "flow_sha256": SOURCE_HASH,
        "pressure_sha256": PRESSURE_HASH,
    })


if __name__ == "__main__":
    main()
