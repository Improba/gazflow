import csv
import io
import tempfile
import unittest
import zipfile
from datetime import datetime
from pathlib import Path

from observer import INPUTS, VISIBLE, check_time, dynamic, read_process, split, wall_time, width
from pronto_zip import contents


def export_record(path, timestamps):
    head = ["Start Time", "09/12/2017 10:00", "End Time", "09/12/2017 10:00:02", "Interval", "1s"]
    with path.open("w", encoding="latin-1", newline="") as out:
        writer = csv.writer(out)
        writer.writerows((head, ["", *INPUTS], ["TIMESTAMP", *INPUTS]))
        writer.writerows([[value, *[str(n) for n in range(len(INPUTS))]] for value in timestamps])


class ObserverTest(unittest.TestCase):
    def test_mask_is_invariant_to_targets_and_future(self):
        one = [1] * len(VISIBLE)
        two = [2] * len(VISIBLE)
        rows = [(one, [4, 5, 6]), (two, [5, 6, 7]), (one, [1, 2, 3])]
        visible, targets = split(rows)
        amended = [(values, [500, 600, 700]) for values, _ in rows]
        new_visible, new_targets = split(amended)
        self.assertNotEqual(targets, new_targets)
        self.assertEqual(list(dynamic(visible)), list(dynamic(new_visible)))
        self.assertEqual(list(dynamic([one, two, two]))[:2], list(dynamic(visible))[:2])
        states = list(dynamic(visible))[1]
        self.assertGreater(states[len(VISIBLE)], states[2 * len(VISIBLE)])

    def test_minute_labels_and_exact_boundary(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).parent) as tmp:
            path = Path(tmp) / "fixture.csv"
            export_record(path, ["09/12/2017 10:00"] * 3)
            rows, summary = read_process(path)
            self.assertEqual((len(rows), summary["dates_a_la_minute"]), (3, 3))
            self.assertEqual(summary["fin"], "2017-09-12T10:00:02")
            export_record(path, ["09/12/2017 10:00", "09/12/2017 10:01", "09/12/2017 10:00"])
            with self.assertRaisesRegex(ValueError, "Horloge discontinue"):
                read_process(path)
        self.assertEqual(wall_time("9/12/2017  14:00:00 PM")[0], datetime(2017, 9, 12, 14))

    def test_excel_clock_checks_absolute_second(self):
        expected = datetime(2018, 6, 26, 11)
        self.assertEqual(check_time("43277.45833", expected), "serial")
        with self.assertRaisesRegex(ValueError, "Horloge discontinue"):
            check_time("43277.45834", expected)

    def test_calibration_rank(self):
        self.assertEqual(width(range(30)), 27)
        with self.assertRaisesRegex(ValueError, "Moins de 30"):
            width(range(29))

    def test_member_crc(self):
        archive = io.BytesIO()
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as writer:
            writer.writestr("file.csv", b"ab\n")
        raw = archive.getvalue()
        self.assertEqual(contents(io.BytesIO(raw), "file.csv", raw), b"ab\n")
        broken = bytearray(raw)
        broken[34] = ord("X")
        with self.assertRaisesRegex(ValueError, "En-tête local"):
            contents(io.BytesIO(raw), "file.csv", broken)


if __name__ == "__main__":
    unittest.main()
