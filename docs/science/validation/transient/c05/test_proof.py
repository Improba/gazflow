import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from audit import INPUTS, POLICY, assess, audit, compare


def sample(t, reduced=True):
    step = t // 300
    return {"t_s": t, "step": step, "step_kg": 2**-34, "cumulative_kg": step * 2**-34,
            "parcels": 5000, "linepack_kg": 1e6, "min_pa": 2e6, "max_pa": 4e6,
            "outside_sha256": "a" * 64,
            "max_per_pipe": 8, "node_count": 4197, "outside": 4,
            "worst_pa": -1e4, "rss_peak_kib": 1024, "elapsed_s": 1 + t / 10,
            "reduced": reduced, "detailed": t % 3600 == 0}


class Proof(unittest.TestCase):
    def setUp(self):
        self.rows = [sample(t) for t in range(300, 86401, 300)]

    def test_numeric_success_retains_pressure_violations(self):
        result = assess(self.rows, 0, True)
        self.assertTrue(result["numerical_pass"])
        self.assertEqual(result["outside_node_steps"], 1152)
        self.assertEqual(result["last_s"], 86400)

    def test_short_prefix_or_failed_process(self):
        self.assertFalse(assess([], 0, True)["numerical_pass"])
        self.assertFalse(assess(self.rows[:-1], 0, True)["numerical_pass"])
        self.assertFalse(assess(self.rows, 137, True)["numerical_pass"])
        self.assertFalse(assess(self.rows[12:], 0, True)["numerical_pass"])

    def test_coverage_mass_and_identity(self):
        for key, value in [("t_s", 300), ("cumulative_kg", 1.1e-7), ("max_per_pipe", 257),
                           ("reduced", False), ("rss_peak_kib", 0), ("node_count", 4196),
                           ("rss_peak_kib", None), ("rss_peak_kib", True), ("step", 287),
                           ("outside", 0), ("min_pa", 5e6), ("step_kg", float("nan")),
                           ("step_kg", 0), ("detailed", False)]:
            rows = self.rows.copy()
            rows[-1] = dict(rows[-1], **{key: value})
            with self.subTest(key=key):
                self.assertFalse(assess(rows, 0, True)["numerical_pass"])

    def test_vmhwm_can_decrease_between_samples(self):
        # Observed in the interrupted reduced run of 16 December.
        self.rows[-2]["rss_peak_kib"] = 255204
        self.rows[-1]["rss_peak_kib"] = 253104
        result = assess(self.rows, 0, True)
        self.assertEqual(result["peak_rss_kib_at_steps"], 255204)
        self.assertTrue(result["numerical_pass"])

    def test_limit_applies_to_the_final_signed_sum(self):
        for r in self.rows:
            r.update(step_kg=0, cumulative_kg=0)
        self.rows[0].update(step_kg=2e-7, cumulative_kg=2e-7)
        self.rows[1]["step_kg"] = -2e-7
        for value in (1e-7, -1e-7, 1.01e-7, -1.01e-7):
            self.rows[-1].update(step_kg=value, cumulative_kg=value)
            with self.subTest(value=value):
                self.assertEqual(assess(self.rows, 0, True)["numerical_pass"], abs(value) <= 1e-7)

    def test_comparison_stops_at_common_hour_and_reports_changed_decisions(self):
        raw = [sample(t, False) for t in range(300, 86401, 300)]
        raw[11].update(max_per_pipe=298, outside_sha256="b" * 64, linepack_kg=1e6 + 4)
        raw[12].update(max_per_pipe=500, rss_peak_kib=8192)
        self.assertTrue(assess(raw, 0, False)["numerical_pass"])
        self.assertEqual(compare(raw, []), {"hours": 0})
        result = compare(raw, self.rows[:14])
        self.assertEqual(result["last_s"], 3600)
        self.assertEqual(result["raw"]["max_per_pipe"], 298)
        self.assertEqual(result["raw"]["peak_rss_kib_at_steps"], 1024)
        self.assertEqual(result["different_violations_at_s"], [3600])
        self.assertEqual(result["max_abs_hourly_delta"]["linepack_kg"], 4)

    def records(self, reduced):
        start = {"inputs": INPUTS, "policy": POLICY if reduced else None}
        end = {"accepted": 288, "hours": 24, "peak_parcels": 5000, "cells": 4292,
               "stages": 576, "rejected": 0, "reductions": 0, "initializer_s": 1,
               "integration_s": 8640, "cumulative_kg": self.rows[-1]["cumulative_kg"]}
        yield "C05-BEGIN " + json.dumps(start)
        for row in self.rows:
            yield "C05 " + json.dumps(dict(row, reduced=reduced))
        yield "C05-END " + json.dumps(end)

    def check(self, lines, mode=True):
        with TemporaryDirectory(dir=Path(__file__).parent) as tmp:
            log = Path(tmp) / "run.log"
            log.write_text("\n".join(lines))
            return audit(log, 0, mode)[0]

    def test_both_policies_require_matching_markers(self):
        for reduced in (True, False):
            lines = list(self.records(reduced))
            self.assertTrue(self.check(["running 1 test", *lines], reduced)["numerical_pass"])
            self.assertFalse(self.check(lines, not reduced)["numerical_pass"])
        for bad in ([], lines + lines, lines[1:], lines[:-1], lines[:2] + lines[3:],
                    [lines[0].replace("0.01", "0.02"), *lines[1:]],
                    [lines[0].replace(INPUTS["GasLib-4197.cs"], "0" * 64), *lines[1:]],
                    [*lines[:-1], lines[-1].replace("288", "287")]):
            self.assertFalse(self.check(bad)["numerical_pass"])

    def test_truncation_or_nonfinite_data_keep_prefix(self):
        lines = list(self.records(True))
        for bad in ('C05 {"t_s":', lines[2].replace("600,", "NaN,"), "C05 {}"):
            result = self.check([*lines[:2], bad])
            self.assertFalse(result["numerical_pass"])
            self.assertEqual(result["last_s"], 300)

    def test_inventory_must_cover_all_pipes_and_match_largest_column(self):
        for count in (1, 3537, 3537 * 8 + 1):
            self.rows[0].update(parcels=count, max_per_pipe=1 if count == 1 else 8)
            with self.subTest(count=count):
                self.assertFalse(assess(self.rows, 0, True)["numerical_pass"])

    def test_final_report_requires_the_full_mesh(self):
        lines = list(self.records(True))
        lines[-1] = lines[-1].replace('"cells": 4292', '"cells": 1')
        self.assertFalse(self.check(lines)["numerical_pass"])

    def test_single_thread_libtest_prefix(self):
        lines = list(self.records(True))
        prefix = "test gaslib4197_global_gas_day_with_parcel_reduction ... "
        self.assertTrue(self.check([prefix + lines[0], *lines[1:]])["numerical_pass"])
        self.assertFalse(self.check(["other " + lines[0], *lines[1:]])["numerical_pass"])
