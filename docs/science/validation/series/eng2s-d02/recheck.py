"""Independently verify the reserved scores against the public worksheet."""

from decimal import Decimal, localcontext
from itertools import groupby
import json
from pathlib import Path
from xml.sax import parseString
from xml.sax.handler import ContentHandler
from zipfile import ZipFile


class ReservedFlow(ContentHandler):
    def __init__(self):
        super().__init__()
        self.observed = []
        self.on_target = False
        self.on_value = False
        self.parts = []

    def startElement(self, name, attrs):
        if name == "c":
            column = attrs["r"]
            self.on_target = column.startswith("B") and int(column[1:]) >= 3467
        if name == "v" and self.on_target:
            self.parts = []
            self.on_value = True

    def characters(self, content):
        if self.on_value:
            self.parts.append(content)

    def endElement(self, name):
        if name == "v" and self.on_value:
            self.observed.append(Decimal("".join(self.parts)))
            self.on_value = False
        if name == "c":
            self.on_target = False


def load(name):
    return json.loads((Path("sealed") / name).read_text(), parse_float=Decimal)


def main():
    source = ReservedFlow()
    with ZipFile("preair_G.xlsx") as workbook:
        parseString(workbook.read("xl/worksheets/sheet1.xml"), source)
    observed = source.observed
    if len(observed) != 867 or list(map(float, observed)) != list(map(float, load("truth.json"))):
        raise ValueError("La vérité extraite indépendamment diffère")
    predictions = load("predictions.json")
    results = load("results.json")
    with localcontext() as context:
        context.prec = 40
        variants = [
            (name, [value for value, _ in model["predictions"]], model["half_width"], results["models"][name]["all"])
            for name, model in predictions["models"].items()
        ]
        variants.append(("persistence", [predictions["persistence"]] * len(observed), None, results["persistence"]["all"]))
        for name, estimates, half_width, expected in variants:
            errors = sorted(abs(value - truth) for value, truth in zip(estimates, observed, strict=True))
            mae = sum(errors) / len(errors)
            values = {"mae": mae, "max": errors[-1], "p95": errors[823]}
            if any(abs(values[key] - expected[key]) > Decimal("1e-14") for key in values):
                raise ValueError(f"Score incohérent pour {name}")
            if half_width is not None and sum(error <= half_width for error in errors) != expected["covered"]:
                raise ValueError(f"Couverture incohérente pour {name}")
            print(f"{name} MAE = {mae:.8f}")
        peak_count = sum(abs(truth) >= predictions["peak_abs_flow"] for truth in observed)
        if peak_count != 0:
            raise ValueError("Le nombre de pointes diffère")
        runs = [len(list(run)) for _, run in groupby(observed)]
        print(f"pointes = {peak_count}, valeurs distinctes = {len(set(observed))}, longueurs des paliers = {runs}")


if __name__ == "__main__":
    main()
