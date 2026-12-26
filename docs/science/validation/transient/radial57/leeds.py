"""Read-only extraction of Leeds water measurements, DOI 10.5518/1439, CC BY 4.0."""

from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import sys
from xml.etree import ElementTree
from zipfile import ZipFile

NAME = "Experimental_and_modelling_Data-Ex_Setup.xlsx"
EXPECTED = "b50d647d3c07fdc7a4f52c212087bb59643b5b4a4d6973cf5ce666dda9193f8e"


def measured(directory):
    path = directory / NAME
    if sha256(path.read_bytes()).hexdigest() != EXPECTED:
        raise ValueError("unexpected Leeds workbook, check source and column layout")
    # In this exact workbook sheet1 is PipelineStepChange. A3:C3 = hours,
    # measured inlet °C, measured outlet °C. Ignore all predicted temperatures.
    with ZipFile(path) as workbook:
        root = ElementTree.fromstring(workbook.read("xl/worksheets/sheet1.xml"))
    rows = root.findall(".//{*}row")[3:]
    if len(rows) != 757:
        raise ValueError("missing records")
    result = []
    for i, row in enumerate(rows):
        triple = []
        for col, cell in zip("ABC", row[:3], strict=True):
            if cell.get("r") != f"{col}{4 + i}" or cell.find("{*}f") is not None:
                raise ValueError("expected raw measurement")
            triple.append(float(cell.findtext("{*}v")))
        hours, inlet, outlet = triple
        if not all(map(isfinite, triple)) or abs(hours * 3600 - i * 200) > 0.019:
            raise ValueError("invalid series or time grid")
        result.append([i * 200, inlet, outlet])
    return result


if __name__ == "__main__":
    print(json.dumps(measured(Path(sys.argv[1])), allow_nan=False))
