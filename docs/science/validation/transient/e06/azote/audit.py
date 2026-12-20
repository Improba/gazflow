"""Relit les chroniques de l'essai N₂ 11 dans le classeur scellé du SINTEF."""

import argparse
from collections import Counter, defaultdict, deque
from dataclasses import dataclass, field
from hashlib import md5, sha256
from itertools import islice
import json
from math import isfinite, ulp
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import BadZipFile, ZipFile


SHA256 = "4416d10029d9c0477caa93901fb7383d8a2196946687430318affd896e5fee61"
MD5 = "2cd5143b6d6d5725d0374555a2e108c5"
SOURCE_DOI = "10.5281/zenodo.3928227"
NS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
REL = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"
VALUE = NS + "v"
FORMULA = NS + "f"
ROW = NS + "row"
SHEET_DATA = NS + "sheetData"


def need(condition, reason):
    if not condition:
        raise ValueError(reason)


def sealed_hashes(path):
    sha, md = sha256(), md5(usedforsecurity=False)
    with path.open("rb") as stream:
        for data in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(data)
            md.update(data)
    need(sha.hexdigest() == SHA256 and md.hexdigest() == MD5, "Empreinte du classeur différente")
    return {"sha256": sha.hexdigest(), "md5_published": md.hexdigest()}


def workbook_layout(book):
    sheets = ET.fromstring(book.read("xl/workbook.xml")).find(NS + "sheets")
    rels = ET.fromstring(book.read("xl/_rels/workbook.xml.rels"))
    paths = {r.attrib["Id"]: r.attrib["Target"] for r in rels if r.attrib["Type"].endswith("/worksheet")}
    layout = {sheet.attrib["name"]: "xl/" + paths[sheet.attrib[REL]] for sheet in sheets}
    need(set(layout) == {"Overview", "Specifications", "Data"}, "Feuilles attendues absentes ou supplémentaires")
    strings = ET.fromstring(book.read("xl/sharedStrings.xml"))
    return layout, ["".join(node.itertext()).strip() for node in strings]


def row_cells(row, strings):
    number = row.attrib["r"]
    result = {}
    seen = set()
    for cell in row:
        address = cell.attrib["r"]
        col = address.rstrip("0123456789")
        need(address == col + number and col not in seen, f"Cellule décalée ou répétée, {address}")
        seen.add(col)
        need(cell.find(FORMULA) is None, f"Formule dans les données, {address}")
        raw = cell.findtext(VALUE)
        if raw is None:
            continue
        kind = cell.get("t", "n")
        if kind == "s":
            index = int(raw)
            need(0 <= index < len(strings), f"Chaîne inconnue, {address}")
            result[col] = strings[index]
        else:
            need(kind == "n", f"Type de cellule incompatible, {address}")
            value = float(raw)
            need(isfinite(value), f"Valeur non finie, {address}")
            result[col] = value
    return int(number), result


def read_rows(book, filename, strings):
    with book.open(filename) as stream:
        for event, node in ET.iterparse(stream, events=("start", "end")):
            if event == "start" and node.tag == SHEET_DATA:
                sheet = node
            if event == "end" and node.tag == ROW:
                yield row_cells(node, strings)
                sheet.remove(node)


def specifications(metadata, overview):
    need(overview[1]["B"] == "License" and overview[1]["C"] == "CC BY 4.0", "Licence inattendue")
    clocks = {metadata[row]["A"]: metadata[row]["B"].split(", ") for row in range(3, 18)}
    need(len(clocks) == 15 and sum(map(len, clocks.values())) == 52
         and len({name for names in clocks.values() for name in names}) == 52, "Inventaire des capteurs incohérent")
    positions = {}
    for row in range(21, 52):
        line = metadata[row]
        for column in ("C", "D", "E", "F", "G"):
            if column in line:
                name = line[column]
                need(name not in positions, f"Distance répétée, {name}")
                positions[name] = {"nominal_25_c_m": line["A"], "actual_10_c_m": line["B"]}
    need(set(positions) == {name for names in clocks.values() for name in names} - {"PT200B", "TT200"},
         "Couverture des positions différente")
    need(metadata[58] == {"A": "Pressure (bar)", "B": "Temperature (°C)"}, "Unités initiales inattendues")
    return clocks, positions, {
        "license": overview[1]["C"], "source_citation": overview[2]["C"],
        "tube_nominal_25_c_m": metadata[55]["A"], "tube_actual_10_c_m": metadata[55]["B"],
        "tube_inner_diameter": overview[6]["C"], "initial_pressure_bar": metadata[59]["A"],
        "initial_temperature_c": metadata[59]["B"],
    }


def bind_columns(header, units, clocks):
    expected = {clock: "s" for clock in clocks}
    expected.update({name: "bar" if name.startswith("PT") else "°C" for names in clocks.values() for name in names})
    need(len(header) == len(expected) and set(header.values()) == expected.keys()
         and header.keys() == units.keys(), "Colonnes ou horloges incompatibles")
    need(all(units[col] == expected[name] for col, name in header.items()), "Unité inattendue dans Data")
    return {name: col for col, name in header.items()}


def time_us(value):
    need(isinstance(value, float) and isfinite(value), "Instant non numérique ou non fini")
    integer = round(value * 1_000_000)
    need(abs(value - integer / 1_000_000) <= ulp(value), "Instant non représentable en microsecondes à un ULP")
    return integer


def cadence_families(clock):
    # Regroupements descriptifs des incréments mesurés dans le fichier scellé.
    if clock == "tPT":
        return ((8, 11), (990, 1001), (33338, 33341))
    if clock in ("tTT", "tTT200"):
        return ((998, 1001), (33998, 34001))
    if clock == "tPT200B":
        return ((190000, 210000),)
    return ((11110, 11112), (44443, 44451))


@dataclass
class Clock:
    families: tuple = ()
    samples: int = 0
    first: int | None = None
    last: int | None = None
    last_row: int | None = None
    before_zero: int | None = None
    after_zero: int | None = None
    blank_rows: int = 0
    steps: Counter = field(default_factory=Counter)
    segment: dict | None = None
    head: list = field(default_factory=list)
    tail: deque = field(default_factory=lambda: deque(maxlen=6))
    nsegments: int = 0
    family_spans: dict = field(default_factory=dict)
    exceptional_steps: list = field(default_factory=list)
    axes_digest: object = field(default_factory=sha256)

    def finish_segment(self):
        self.nsegments += 1
        if len(self.head) < 6:
            self.head.append(self.segment)
        else:
            self.tail.append(self.segment)

    def add(self, time, row):
        if self.last is None:
            self.first = time
        else:
            step = time - self.last
            need(step > 0, f"Horloge répétée ou rétrograde, ligne {row}")
            self.blank_rows += row - self.last_row - 1
            self.steps[step] += 1
            self.describe_step(step, time, row)
            if self.segment is None or self.segment["step_us"] != step:
                if self.segment is not None:
                    self.finish_segment()
                self.segment = {"step_us": step, "first_us": self.last, "last_us": time, "intervals": 0}
            self.segment["last_us"] = time
            self.segment["intervals"] += 1
        if time < 0:
            self.before_zero = time
        elif self.after_zero is None:
            self.after_zero = time
        self.samples += 1
        self.last, self.last_row = time, row
        self.axes_digest.update(time.to_bytes(8, "little", signed=True))

    def describe_step(self, step, time, row):
        for lower, upper in self.families:
            if lower <= step <= upper:
                span = self.family_spans.setdefault((lower, upper), {
                    "step_band_us": [lower, upper], "first_us": self.last, "last_us": time, "intervals": 0,
                })
                span["last_us"] = time
                span["intervals"] += 1
                return
        if self.families:
            self.exceptional_steps.append(dict(step_us=step, from_us=self.last, to_us=time, to_row=row))

    def report(self):
        need(self.samples > 1, "Horloge sans couverture")
        self.finish_segment()
        return dict(samples=self.samples, first_us=self.first, last_us=self.last, last_negative_us=self.before_zero,
                    first_nonnegative_us=self.after_zero, internal_blank_rows=self.blank_rows,
                    step_counts_us=dict(sorted(self.steps.items())), step_segments=self.nsegments,
                    first_segments=self.head, remaining_last_segments=list(self.tail),
                    cadence_families=list(self.family_spans.values()), exceptional_steps=self.exceptional_steps,
                    axis_sha256_int64le_us=self.axes_digest.hexdigest())


@dataclass
class Sensor:
    samples: int = 0
    missing: int = 0
    lowest: tuple | None = None
    highest: tuple | None = None
    first: tuple | None = None
    last: tuple | None = None

    def add(self, value, time, row):
        if value is None:
            self.missing += 1
            return
        need(isinstance(value, float) and isfinite(value), f"Mesure non numérique ou non finie, ligne {row}")
        sample = (value, time, row)
        if self.lowest is None or value < self.lowest[0]:
            self.lowest = sample
        if self.highest is None or value > self.highest[0]:
            self.highest = sample
        if self.first is None:
            self.first = sample
        self.last = sample
        self.samples += 1

    def report(self, unit, position, clock):
        need(self.samples > 0, f"Mesures absentes sur {clock}")
        fields = ("value", "time_us", "worksheet_row")
        return dict(unit=unit, position_m=position, clock=clock, samples=self.samples,
                    missing_on_clock_rows=self.missing, minimum=dict(zip(fields, self.lowest, strict=True)),
                    maximum=dict(zip(fields, self.highest, strict=True)), first=dict(zip(fields, self.first, strict=True)),
                    last=dict(zip(fields, self.last, strict=True)))


def ingest(rows, columns, clocks):
    timelines = {name: Clock(cadence_families(name)) for name in clocks}
    sensors = {name: Sensor() for names in clocks.values() for name in names}
    linked = {clock: [(columns[name], sensors[name]) for name in names] for clock, names in clocks.items()}
    primary = {clock: set() for clock in ("tPT", "tTT")}
    window = {clock: (0, 0) for clock in clocks}
    expected_columns = set(columns.values())
    previous_row = 3
    for index, row in rows:
        need(index == previous_row + 1 and row.keys() <= expected_columns, f"Ligne absente ou inattendue, {index}")
        for name, timeline in timelines.items():
            cells = linked[name]
            raw = row.get(columns[name])
            if raw is None:
                need(all(col not in row for col, _ in cells), f"Mesure sans instant, {name} ligne {index}")
                continue
            time = time_us(raw)
            timeline.add(time, index)
            if name in primary:
                primary[name].add(time)
            head, _ = window[name]
            window[name] = (head or index, index)
            for col, sensor in cells:
                sensor.add(row.get(col), time, index)
        previous_row = index
    return timelines, sensors, window, previous_row, len(primary["tPT"] & primary["tTT"])


def audit(path):
    seals = sealed_hashes(path)
    with ZipFile(path) as book:
        layout, strings = workbook_layout(book)
        overview = dict(read_rows(book, layout["Overview"], strings))
        metadata = dict(read_rows(book, layout["Specifications"], strings))
        clocks, positions, note = specifications(metadata, overview)
        rows = read_rows(book, layout["Data"], strings)
        top = dict(islice(rows, 3))
        need(set(top) == {1, 2, 3}, "En-tête de Data incomplet")
        columns = bind_columns(top[1], top[3], clocks)
        timelines, sensors, window, last_row, shared_primary = ingest(rows, columns, clocks)
    signals = {name: sensors[name].report(top[3][columns[name]], positions.get(name), clock)
               for clock, names in clocks.items() for name in names}
    axes = {}
    digests = defaultdict(list)
    for clock, timeline in timelines.items():
        head, tail = window[clock]
        axis = timeline.report()
        axes[clock] = {**axis, "first_data_row": head, "last_data_row": tail,
                       "leading_blank_rows": head - 4, "trailing_blank_rows": last_row - tail}
        digests[axis["axis_sha256_int64le_us"]].append(clock)
    return dict(schema="gazflow-e06-azote11-audit/v1", archive_doi=SOURCE_DOI, archive=seals, workbook=note,
                data_last_row=last_row, clocks=axes, signals=signals, exact_tpt_ttt_matches=shared_primary,
                identical_clock_groups=[group for group in digests.values() if len(group) > 1])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("workbook", type=Path)
    args = parser.parse_args()
    try:
        report = audit(args.workbook)
    except (ValueError, KeyError, TypeError, ArithmeticError, OSError, BadZipFile, ET.ParseError) as error:
        print(json.dumps({"status": "refused", "reason": str(error)}, ensure_ascii=False))
        return 2
    print(json.dumps(report, indent=2, ensure_ascii=False, allow_nan=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
