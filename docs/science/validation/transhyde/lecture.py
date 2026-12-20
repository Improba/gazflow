import re
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile


def lignes(i, k):
    with ZipFile(Path(__file__).parent / f"1-s2.0-S2949821X26001195-mmc{i}.xlsx") as z:
        name = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
        strings = []
        if "xl/sharedStrings.xml" in z.namelist():
            strings = [
                "".join(t.text or "" for t in s.iter(name + "t"))
                for s in ET.fromstring(z.read("xl/sharedStrings.xml"))
            ]
        with z.open(f"xl/worksheets/sheet{k + 1}.xml") as file:
            for _, row in ET.iterparse(file):
                if row.tag != name + "row":
                    continue
                values = {}
                for c in row.findall(name + "c"):
                    v = c.findtext(name + "v")
                    if v is None:
                        continue
                    value = strings[int(v)] if c.get("t") == "s" else v
                    values[re.sub("[0-9]", "", c.get("r"))] = value
                if values:
                    yield int(row.get("r")), values
                row.clear()
