"""Audit the local paired benchmark without launching any simulations."""

from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from paired import analyze, main, schedule


class TestPaired(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = json.loads(Path(__file__).with_name("results.json").read_bytes())

    def rows(self, report=None):
        if report is None:
            report = self.report
        for law, pair, arm in schedule(False):
            data = report["samples"][law]
            # Reconstruct a controlled replay of the report contract. Warm-up
            # and process counters are deliberately synthetic in this test.
            ms = data[arm][max(pair - 1, 0)]
            detail = deepcopy(report["identities"][law])
            detail.update(initializer_ms=1, requested_newton_policy="auto")
            detail["proof"]["newton_default"] = True
            record = dict(report["inputs"], detail=detail, duration_ms=ms,
                          outcome="over_budget" if ms >= 2000 else "within_budget")
            yield dict(key=(law, "embedded", pair, "default"), arm=arm,
                       binary_sha256=report["binaries"][arm], record=record,
                       returncode=int(ms >= 2000), elapsed_s=ms / 1000 + 1,
                       peak_rss_kib=100, cpu_s=1)

    def test_duplicate_build_rejected_before_start(self):
        with TemporaryDirectory() as directory:
            log, before, after = (Path(directory) / name for name in ("log", "before", "after"))
            for binary in (before, after):
                binary.write_bytes(b"same build")
            with patch("sys.argv", ["paired", str(log), "--run", str(before), str(after)]):
                with self.assertRaisesRegex(ValueError, "Two different builds"):
                    main()
            self.assertFalse(log.exists())

    def test_summary(self):
        self.assertEqual(analyze(self.rows()), self.report)

    def test_friction_replay(self):
        path = Path(__file__).resolve().parents[1] / "friction85" / "results.json"
        report = json.loads(path.read_bytes())
        self.assertEqual(analyze(self.rows(report)), report)
        for key in ("inputs", "identities"):
            self.assertEqual(report[key], self.report[key])

    def test_missing_or_unpaired_runs(self):
        rows = list(self.rows())
        with self.assertRaises(ValueError):
            analyze(rows[:-1])
        rows[1], rows[2] = rows[2], rows[1]
        with self.assertRaises(ValueError):
            analyze(rows)

    def test_incompatible_inputs_counters_or_trajectory(self):
        for field in ("network_hash", "accepted_steps", "series_sha256", "rayon_threads"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                rows = list(self.rows())
                record = rows[1]["record"]
                detail = record["detail"]
                for source in (record, detail, detail["proof"]):
                    if field in source:
                        source[field] = "c" * 64 if "hash" in field or "sha256" in field else 2
                        break
                analyze(rows)
