"""Recheck the archived decisions without a solver or network access."""
import json
from pathlib import Path
import unittest

from compare import compare


class PairedCheck(unittest.TestCase):
    def setUp(self):
        self.data = json.loads(Path(__file__).with_name("results.json").read_text())

    def replay(self):
        lines = []
        for tag, group in (("FRONT109", "pipe"), ("TRANSFER109", "networks")):
            for row in self.data[group]:
                raw = {k: v for k, v in row.items() if not k.endswith("_screen")}
                lines.append(tag + " " + json.dumps(raw))
        return compare("\n".join(lines + ["test result: ok."]))

    def test_archive(self):
        self.assertEqual(self.replay(), self.data)

    def test_missing_case(self):
        self.data["networks"].pop()
        with self.assertRaises(ValueError):
            self.replay()

    def test_peak_can_fail_with_an_accurate_final_state(self):
        row = next(r for r in self.data["pipe"] if r["tin"] == 300)
        row["peak_d"] = 1001
        self.assertEqual(self.replay()["failures"], [[(300, row["cells"], row["steps"]), "peak_screen"]])

    def test_improvement_required_even_below_screen(self):
        row = next(r for r in self.data["networks"] if r["cells"] == 72)
        row["d"] = row["peak_d"] = 50
        self.assertEqual(self.replay()["failures"], [[("fork", 72), "d"]])

    def test_refusal_is_retained(self):
        self.data["networks"][0] = {"name": "diamond", "cells": 4, "refusal_step": 2}
        self.assertEqual(self.replay()["failures"], [[("diamond", 4), "refused"]])


if __name__ == "__main__":
    unittest.main()
