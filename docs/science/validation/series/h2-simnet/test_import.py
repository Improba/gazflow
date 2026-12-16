"""Protocol tests run without the third-party archive."""
import csv
import io
import unittest

from simnet import CHANNELS, LABELS, convert, read_csv, split


class ImportTest(unittest.TestCase):
    def fixture(self, n=5):
        return [[i, *[0.1] * 12, *[-2.0] * 4, *[0] * 8] for i in range(n)]

    def decode(self, rows, header=None):
        data = io.StringIO()
        out = csv.writer(data)
        out.writerow(header or ["Timestamp", *CHANNELS, *LABELS])
        out.writerows(rows)
        return list(read_csv(data.getvalue().encode(), count=5))

    def test_strict_grid_and_schema(self):
        for index, value in ((0, 0), (1, -1), (12, "nan"), (16, "inf"), (18, 1)):
            data = self.fixture()
            data[1][index] = value
            with self.assertRaises(ValueError):
                self.decode(data)
        with self.assertRaises(ValueError):
            self.decode(self.fixture(), [*CHANNELS, *LABELS])
        with self.assertRaises(ValueError):
            self.decode(self.fixture(4))

    def test_si_and_split_do_not_expose_truth_or_labels(self):
        rows = self.decode(self.fixture())
        self.assertEqual(rows[1]["PS1"], 100000.0)
        self.assertEqual(rows[1]["MFS4"], -2)
        clean = [dict(row) for row in rows]
        clean[1]["PS2"] += 1
        config = {"calibration_seconds_half_open": [0,2], "gap_seconds_half_open": [2,3],
                  "evaluation_seconds_half_open": [3,5], "hidden": ["PS2", "MFS4"]}
        training, trial, truth = split(rows, clean, config)
        self.assertEqual(len(training["events"]), 32)
        self.assertEqual(len(trial["events"]), 28)
        self.assertFalse({"PS2", "MFS4"}.intersection(e["sensor"] for e in trial["events"]))
        self.assertEqual(trial["window_start_utc_ms"], 3000)
        self.assertEqual(truth[0]["PS2"], 100000)
        clean[4]["PS2"] += 20
        clean[4]["PS1"] += 1
        self.assertEqual(split(rows, clean, config)[1], trial)
        with self.assertRaises(ValueError):
            split(rows, clean, config | {"evaluation_seconds_half_open": [1,5]})

    def test_invalid_archive_refused_before_any_output(self):
        from pathlib import Path
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "wrong.zip").write_bytes(b"bad")
            with self.assertRaises(ValueError):
                convert(root / "wrong.zip", root / "dest")
            self.assertFalse((root / "dest").exists())


if __name__ == "__main__":
    unittest.main()
