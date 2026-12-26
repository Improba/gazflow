"""Relecture S3 sur deux dates synthétiques, sans fichiers GasLib."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import newton57 as audit
import paires57 as pairs


class Reading(unittest.TestCase):
    def setUp(self):
        limited = patch.multiple(audit, DAY=600, COMMON=range(300, 601, 300))
        limited.start()
        self.addCleanup(limited.stop)
        self.dump = [
            {"time_s": t, audit.M: 4000., audit.P: {f"source_{k}": 6e6 for k in range(1, 136)},
             audit.Q: {f"q{k}": -5. for k in range(170)}} for t in (150, 300, 450, 600)
        ]

    def test_published_pairs(self):
        path = Path(__file__).parent
        result = json.loads((path / "paires57.json").read_bytes())
        runs = json.loads((path / "newton57.json").read_bytes())["runs"]
        self.assertEqual(result["pairs"], 20)
        self.assertFalse(result["performance_qualified"])
        for estimator in audit.ESTIMATORS:
            group = result["comparisons"][estimator]
            for arm in pairs.ARMS:
                detail = runs[f"{arm}-{estimator}"]
                self.assertEqual(group["identity"]["samples_sha256"], detail["samples_sha256"])
                self.assertEqual(group["calls"][arm]["assembly"], detail["calls_ns"]["assembly"][0])
                for data in group[arm].values():
                    self.assertEqual(len(data["values"]), result["pairs"])
                    self.assertEqual(pairs.metrics(data["values"]), data)
            for field in ("duration_ms", "cpu_s"):
                a, b = [group[arm][field]["values"] for arm in pairs.ARMS]
                expected = pairs.metrics([100 * (y/x - 1) for x, y in zip(a, b, strict=True)])
                self.assertEqual(expected, group[field + "_paired_change_percent"])

    def test_compare_every_point_at_common_times(self):
        coarse = audit.trajectory(self.dump[1::2], 300)
        finer = deepcopy(self.dump)
        finer[0][audit.M] += 10.
        finer[1][audit.P]["source_14"] -= 50.
        finer[3][audit.Q]["q0"] += 1.
        peaks = audit.compare(coarse, audit.trajectory(finer, 150))
        self.assertEqual(peaks[audit.M]["absolute"], 0.)
        self.assertEqual(peaks[audit.P], dict(absolute=50., time_s=300, point="source_14"))
        self.assertEqual(peaks[audit.Q], dict(absolute=1., time_s=600, point="q0"))
        with self.assertRaises(ValueError):
            audit.compare(coarse, {300: coarse[300]})

    def test_reject_incomplete_or_corrupted_inputs_even_between_common_times(self):
        with self.assertRaises(ValueError):
            audit.trajectory(self.dump[:-1], 150)
        for key, value in [("time_s", 300), (audit.M, float("nan")), (audit.Q, {})]:
            with self.subTest(field=key), self.assertRaises(ValueError):
                audit.trajectory([{**self.dump[0], key: value}, *self.dump[1:]], 150)
        with TemporaryDirectory() as folder:
            path = Path(folder) / "dump.json"
            original = json.dumps(self.dump).encode()
            path.write_bytes(original + b"\n")
            with self.assertRaises(ValueError):
                audit.read_verified(path, sha256(original).hexdigest())

    def test_unchanged_terminal_hash_does_not_certify_the_whole_day(self):
        baseline = dict.fromkeys(audit.FIELDS, 1)
        baseline.update(duration_ms=10, gerg_evaluations=3, dump_sha256="a" * 64,
                        samples_sha256="b" * 64, calls_ns={"assembly": [50, 1], "linear_solve": [25, 1]})
        faster = deepcopy(baseline)
        faster["duration_ms"] = 9
        faster["calls_ns"]["assembly"][0] -= 5
        self.assertTrue(audit.reduction(baseline, faster)["identical"])
        self.assertEqual(audit.reduction(baseline, faster)["saved_assemblies"], 5)
        faster["samples_sha256"] = "c" * 64
        self.assertFalse(audit.reduction(baseline, faster)["identical"])


class PairedTiming(unittest.TestCase):
    def test_schedule_statistics_and_sample_guard(self):
        rows = []
        for estimator, pair, arm in pairs.schedule():
            calls = {"linear_solve": (10, 100), "assembly": (50 if arm == "reference" else 40, 100)}
            duration = (pair or 1000) * (1 if arm == "reference" else .75)
            sample = dict.fromkeys(audit.FIELDS, 1)
            sample.update(samples_sha256=estimator, gerg_evaluations=3, binary_sha256="b",
                          calls_ns=calls, duration_ms=duration, cpu_s=duration / 1000,
                          elapsed_s=duration / 900, peak_rss_kib=400)
            rows.append(dict(key=(estimator, pair, arm), record=sample, meta={}))
        self.assertEqual(len(rows), 84)
        self.assertEqual([r["key"][2] for r in rows[:6]],
                         ["reference", "candidate", "candidate", "reference", "reference", "candidate"])
        data = {"input_hashes": {}, "conditions_hash": "a", "network_hash": "b"}
        with patch.object(pairs, "inspect_run", side_effect=lambda r, *_: (data, r)):
            report = pairs.analyze(rows)
            self.assertFalse(report["performance_qualified"])
            for group in report["comparisons"].values():
                self.assertEqual(group["reference"]["duration_ms"]["p95"], 19)
                self.assertEqual(group["reference"]["duration_ms"]["median"], 10.5)
                self.assertEqual(group["duration_ms_paired_change_percent"]["median"], -25)
            for bad in (rows[:-1], [rows[1], rows[0], *rows[2:]]):
                with self.assertRaises(ValueError):
                    pairs.analyze(bad)
            rows[-1]["record"]["samples_sha256"] = "modified"
            with self.assertRaises(ValueError):
                pairs.analyze(rows)


if __name__ == "__main__":
    unittest.main()
