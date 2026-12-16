"""Falsification du contrat de mesure sur des fichiers construits, sans données terrain."""
import json
from hashlib import sha256
from pathlib import Path
import tempfile
from contextlib import redirect_stdout
from io import StringIO
from unittest.mock import patch
import unittest

from compare_series import InvalidSeries
from check_holdout import inspect, main


class NetworkHoldout(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.channels = [
            ("A", "pressure_pa_abs", "Pa_abs", "predicted", 5000000),
            ("B", "mass_flow_kg_s", "kg/s", "predicted", -3),
            ("C", "temperature_k", "K", "predicted", 300),
            ("D", "command", "1", "input", 1),
        ]
        self.manifest = {
            "schema": "gazflow-network-holdout/1", "source": "https://example.org/test",
            "license": "synthetic", "version": "1", "kind": "constructed", "step_s": 60,
            "calibration": [0, 60], "validation": [120, 180],
            "origin_utc": "2025-01-03T00:00:00Z",
            "channels": [dict(object_id=o, quantity=q, unit=u, role=r, uncertainty=0.1)
                         for o, q, u, r, _ in self.channels],
        }
        self.records = [dict(t_s=t, object_id=o, quantity=q, quality="good", value=x)
                        for t in (0, 60, 120, 180) for o, q, _, _, x in self.channels]
        self.geometry = self.root / "geometry"
        self.geometry.write_text("A,B,C,D")
        self.signal = self.root / "signal"

    def run_check(self, change=False):
        self.signal.write_text(json.dumps(self.records))
        for kind, path in (("geometry", self.geometry), ("signals", self.signal)):
            self.manifest[kind + "_sha256"] = sha256(path.read_bytes()).hexdigest()
        if change:
            self.signal.write_text("[]")
        return inspect(self.manifest, self.geometry, self.signal)

    def test_only_prescribed_channels_visible_in_held_out_input(self):
        report = self.run_check()
        self.assertEqual(len(report["calibration"]), 8)
        self.assertEqual(len(report["validation_inputs"]), 2)
        self.assertTrue(all(r["quantity"] == "command" for r in report["validation_inputs"]))
        self.assertEqual(len(report["withheld"]), 6)
        self.assertEqual(report["physical_validation"], "not_assessed")

    def test_cli_writes_separate_hashed_files(self):
        self.run_check()
        args = self.root / "contract"
        args.write_text(json.dumps(self.manifest))
        dest = self.root / "split"
        log = StringIO()
        with patch("sys.argv", ["check_holdout", *map(str, (args, self.geometry, self.signal, dest))]), \
                redirect_stdout(log):
            self.assertEqual(main(), 0)
        summary = json.loads(log.getvalue())
        for part in ("calibration", "validation_inputs", "withheld"):
            blob = (dest / (part + ".json")).read_bytes()
            self.assertEqual(sha256(blob).hexdigest(), summary[part]["sha256"])
            records = json.loads(blob)
            self.assertEqual(len(records), summary[part]["n"])
            if part == "validation_inputs":
                self.assertEqual({r["object_id"] for r in records}, {"D"})

    def test_no_time_leakage_or_observation_as_input(self):
        for bad in ([60, 180], [0, 60], [121, 180]):
            self.manifest["validation"] = bad
            with self.assertRaises(InvalidSeries):
                self.run_check()
        self.manifest["validation"] = [120, 180]
        self.manifest["channels"][0]["role"] = "input"
        with self.assertRaises(InvalidSeries):
            self.run_check()

    def test_missing_duplicate_compromised_and_invalid_values(self):
        records = self.records
        for bad in (records[:-1], records + records[:1], records[:-4],
                    [],
                    *[[dict(records[0], **{k: v})] + records[1:] for k, v in (
                        ("t_s", True), ("quality", "suspect"), ("value", -1),
                        ("value", float("nan")), ("object_id", "extra"))]):
            self.records = bad
            with self.assertRaises(InvalidSeries):
                self.run_check()
        self.records = records
        with self.assertRaises(InvalidSeries):
            self.run_check(change=True)

    def test_reject_ambiguous_units_uncertainty_or_duplicates(self):
        for key, bad in (("unit", "bar"), ("uncertainty", 0), ("role", "sensor")):
            saved = self.manifest["channels"][0]
            self.manifest["channels"][0] = dict(saved, **{key: bad})
            with self.assertRaises(InvalidSeries):
                self.run_check()
            self.manifest["channels"][0] = saved
        self.manifest["channels"].append(self.manifest["channels"][0])
        with self.assertRaises(InvalidSeries):
            self.run_check()


if __name__ == "__main__":
    unittest.main()
