"""Adversarial checks on the paired comparison, independent of CI hardware."""
import contextlib
import io
import unittest

import triangle as t


def fixture(machine):
    samples = [dict.fromkeys(t.FIELDS, 1.0) | {
        "time_s": i * 1800, "linepack_msm3": 1e-6, "balance_kg": 0.0,
    } for i in range(49)]
    rows = [dict(friction=law, segments_per_pipe=n, dt_s=dt, input_sha256=t.DIGEST,
                 rho_std_kg_m3=1, accepted_steps=86400 // dt, rejected_steps=0,
                 max_balance_kg=0, samples=[s.copy() for s in samples])
            for law, (n, dt) in t.CASES]
    return dict(revision="a"*40, machine=machine, runner=t.MACHINES[machine],
                rustc="rustc 1.88.0 (build)", system={}, process_s=[99, 3, 5, 1, 4, 2],
                runs=[rows] * 6)


class NativeComparison(unittest.TestCase):
    def setUp(self):
        self.x, self.arm = [fixture(m) for m in ("x86_64", "aarch64")]

    def compare(self, *reports):
        with contextlib.redirect_stdout(io.StringIO()):
            return t.check(reports, self.x["revision"])

    def test_warmup_excluded(self):
        result = self.compare(self.x, self.arm)
        self.assertEqual(result["process_s"]["aarch64"]["median"], 3)
        self.assertEqual(result["max_spread"]["Pa"], 0)

    def test_incomplete_or_duplicate_pair(self):
        for reports in ([self.arm], [self.arm, self.arm]):
            with self.assertRaises(ValueError):
                self.compare(*reports)
        self.arm["runner"] = "X64"
        with self.assertRaises(ValueError):
            self.compare(self.x, self.arm)

    def test_bad_trace(self):
        for key, value in (("input_sha256", "incorrect"), ("segments_per_pipe", 10),
                           ("rejected_steps", 1), ("max_balance_kg", 0.000011),
                           ("balance_kg", float("nan")), ("time_s", 11),
                           ("p2_bar_abs", 1.00000002), ("pipe_2_sm3_s", 1.000002)):
            arm = fixture("aarch64")
            row = arm["runs"][0][0]
            target = row if key in row else row["samples"][21]
            target[key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.compare(self.x, arm)

    def test_repeat_spread_includes_both_extremes(self):
        for i, delta in enumerate([-0.0000007, 0.0000007]):
            rows = fixture("aarch64")["runs"][0]
            rows[-1]["samples"][-1]["entry_1_sm3_s"] += delta
            self.arm["runs"][i] = rows
        with self.assertRaisesRegex(ValueError, "spread"):
            self.compare(self.arm, self.x)
