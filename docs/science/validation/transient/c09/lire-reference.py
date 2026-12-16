"""Extract C09 formula caches from a calculated workbook, using only the standard library."""
import argparse
import json
import math
from pathlib import Path
from xml.etree import ElementTree
from zipfile import ZipFile


CHECKS = {
    "/allocation_mass_kg": "J18",
    "/opening_stock/mass_kg": "F6",
    "/opening_stock/gas_eur": "G6",
    "/purchases/mass_kg": "F7",
    "/purchases/gas_eur": "G7",
    "/fuel/mass_kg": "F10",
    "/fuel/gas_eur": "G10",
    "/losses/loss_meter/mass_kg": "F11",
    "/losses/loss_meter/gas_eur": "G11",
    "/electricity_eur": "F18",
    "/shared_cost_eur": "J19",
    "/closing_stock/mass_kg": "F12",
    "/closing_stock/gas_eur": "G12",
    "/closing_stock/shared_eur": "H12",
    "/closing_stock/total_eur": "I12",
    "/deliveries/D1/mass_kg": "F8",
    "/deliveries/D1/gas_eur": "G8",
    "/deliveries/D1/shared_eur": "H8",
    "/deliveries/D1/total_eur": "I8",
    "/deliveries/D1/total_eur_per_mwh_gross": "J8",
    "/deliveries/D2/mass_kg": "F9",
    "/deliveries/D2/gas_eur": "G9",
    "/deliveries/D2/shared_eur": "H9",
    "/deliveries/D2/total_eur": "I9",
    "/deliveries/D2/total_eur_per_mwh_gross": "J9",
    "/total_input_eur": "J21",
    "/total_allocated_eur": "J22",
    "/signed_residual_eur": "J23",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("workbook", type=Path)
    parser.add_argument("--check", type=Path, help="Compare to frozen JSON instead of printing it")
    arguments = parser.parse_args()
    with ZipFile(arguments.workbook) as workbook:
        sheet = ElementTree.fromstring(workbook.read("xl/worksheets/sheet1.xml"))

    cells = {cell.attrib["r"]: cell for cell in sheet.findall(".//{*}c")}
    errors = [name for name, cell in cells.items() if cell.attrib.get("t") == "e"]
    if errors:
        raise ValueError(f"Spreadsheet errors: {errors}")

    def result(address):
        cell = cells[address]
        if cell.find("{*}f") is None:
            raise ValueError(f"{address} is not a formula")
        value = float(cell.findtext("{*}v"))
        if not math.isfinite(value):
            raise ValueError(f"{address} is not finite")
        return value

    for address in ("C13", "D13", "E13"):
        if result(address) != 0.0:
            raise ValueError(f"Unbalanced provenance at {address}")
    values = {pointer: result(address) for pointer, address in CHECKS.items()}

    if arguments.check is None:
        print(json.dumps(values, indent=2))
    else:
        expected = json.loads(arguments.check.read_text())
        if set(expected) != set(values):
            raise ValueError("Formula fixture keys differ")
        for pointer, value in values.items():
            if abs(value - expected[pointer]) > 1e-10:
                raise ValueError(f"{pointer}: {value} != {expected[pointer]}")
        print(f"{len(values)} résultats recoupés et trois bilans par origine fermés.")


if __name__ == "__main__":
    main()
