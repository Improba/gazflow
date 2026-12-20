import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from xml.etree import ElementTree as ET

import audit as a


class AuditTest(unittest.TestCase):
    def test_refuses_an_unsealed_input(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "azote.xlsx"
            path.write_bytes(b"not the sealed archive")
            with self.assertRaisesRegex(ValueError, "Empreinte"):
                a.sealed_hashes(path)

    def test_refuses_a_mislabeled_pressure(self):
        header = {"A": "tPT", "B": "PT201"}
        self.assertEqual(a.bind_columns(header, {"A": "s", "B": "bar"}, {"tPT": ["PT201"]}),
                         {"tPT": "A", "PT201": "B"})
        with self.assertRaisesRegex(ValueError, "Unité"):
            a.bind_columns(header, {"A": "s", "B": "kPa"}, {"tPT": ["PT201"]})

    def test_refuses_formula_nonfinite_duplicate_and_misplaced_cells(self):
        ns = a.NS.removeprefix("{").removesuffix("}")
        bad = {
            "Formule": '<c r="A4"><f>1+1</f><v>2</v></c>',
            "non finie": '<c r="A4"><v>1e999</v></c>',
            "répétée": '<c r="A4"/><c r="A4"><v>2</v></c>',
            "décalée": '<c r="A5"><v>2</v></c>',
        }
        for error, cells in bad.items():
            with self.subTest(error=error):
                row = ET.fromstring(f'<row xmlns="{ns}" r="4">{cells}</row>')
                with self.assertRaisesRegex(ValueError, error):
                    a.row_cells(row, [])

    def test_keeps_computational_roundoff_and_refuses_submicrosecond_reinterpretation(self):
        self.assertEqual(a.time_us(-5.1830000000000001e-2), -51830)
        with self.assertRaisesRegex(ValueError, "microsecondes"):
            a.time_us(.0000005)

    def test_detects_duplicate_or_reversed_time_and_reports_holes(self):
        timeline = a.Clock(a.cadence_families("tPT"))
        timeline.add(-10, 4)
        timeline.add(0, 6)
        for instant in (-1, 0):
            with self.assertRaisesRegex(ValueError, "répétée ou rétrograde"):
                timeline.add(instant, 7)
        timeline.add(505, 7)
        report = timeline.report()
        self.assertEqual(report["internal_blank_rows"], 1)
        self.assertEqual(report["first_nonnegative_us"], 0)
        self.assertEqual(report["exceptional_steps"], [{"step_us": 505, "from_us": 0, "to_us": 505, "to_row": 7}])

    def test_missing_sensor_value_and_orphan_are_distinct(self):
        columns = {"tPT": "A", "PT201": "B", "tTT": "C", "TT201": "D"}
        clocks = {"tPT": ["PT201"], "tTT": ["TT201"]}
        present = [(4, {"A": 0., "B": 1., "C": 0., "D": 9.}), (5, {"A": .00001, "C": .001, "D": 8.})]
        _, sensors, _, _, _ = a.ingest(present, columns, clocks)
        self.assertEqual(sensors["PT201"].missing, 1)
        with self.assertRaisesRegex(ValueError, "Mesure sans instant"):
            a.ingest([(4, {"B": 1.})], columns, clocks)

    def test_published_audit_keeps_clocks_and_extrema_distinct(self):
        report = json.loads(Path(__file__).with_name("observations.json").read_bytes())
        self.assertEqual(report["archive"]["sha256"], a.SHA256)
        self.assertEqual(len(report["clocks"]), 15)
        self.assertEqual(len(report["signals"]), 52)
        self.assertEqual(report["exact_tpt_ttt_matches"], 400)
        self.assertEqual(sum(v["samples"] for v in report["signals"].values()), 1_468_263)
        self.assertEqual(sum(v["missing_on_clock_rows"] for v in report["signals"].values()), 0)
        self.assertEqual(report["signals"]["TT273"]["minimum"]["time_us"], 2_549_143)
        self.assertEqual(report["clocks"]["tPT200B"]["exceptional_steps"][0]["step_us"], 400_090)
