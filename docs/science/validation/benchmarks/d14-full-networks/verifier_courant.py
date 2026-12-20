"""Relecture hors ligne des paires publiées, chauffe exclue."""
import json
from math import isfinite
from pathlib import Path
from statistics import median
import unittest

HERE = Path(__file__).parent
DATA = json.loads((HERE / "courant.json").read_bytes())
DOC = (HERE / "courant.md").read_text(encoding="utf-8")


def display(value, digits=3):
    return f"{value:.{digits}f}".replace(".", ",").replace("-", "−")


class Courant(unittest.TestCase):
    def test_reference(self):
        old = json.loads((HERE / "mesures-20-decembre.json").read_bytes())["gaslib135"]
        self.assertEqual(DATA["build_sha256"]["base"], old["bench_sha256"])
        self.assertNotEqual(DATA["build_sha256"]["candidate"], old["bench_sha256"])
        self.assertEqual(DATA["harness_sha256"], old["launcher_sha256"])
        self.assertEqual(DATA["samples"], old["samples"])
        counters = DATA["diagnostics"].copy()
        stations = counters.pop("station_modes_at_end")
        self.assertEqual(len(stations), 29)
        self.assertEqual(set(stations.values()), {"bypass"})
        self.assertEqual(counters, old["detail"])
        self.assertEqual((DATA["cpu_quota"], DATA["rayon_threads"], DATA["phase_timers"]), (2, 2, False))
        self.assertEqual(DATA["settings"]["GAZFLOW_D14_MAX_STEP"], "300")

    def test_paired_results(self):
        self.assertEqual(DATA["row_columns"], ["pair", "arm", "simulation_ms", "elapsed_s", "cpu_s", "peak_rss_kib"])
        self.assertEqual(len(DATA["rows"]), 42)
        arms = ("base", "candidate")
        values = {arm: [] for arm in arms}
        for index, row in enumerate(DATA["rows"]):
            pair, order = divmod(index, 2)
            self.assertEqual(row[:2], [pair, arms[order ^ (pair % 2)]])
            self.assertEqual(len(row), 6)
            self.assertTrue(all(isfinite(v) and v > 0 for v in row[2:]))
            self.assertLessEqual(row[2], row[3] * 1000)
            if pair:
                values[row[1]].append(row)
                self.assertGreaterEqual(row[2], 2000)
        changes = [100 * (y[2] / x[2] - 1) for x, y in zip(*values.values(), strict=True)]
        wins = [v < 0 for v in changes]
        self.assertEqual(sum(wins[:6]), 6)
        self.assertLess(median(changes[:6]), 0)
        self.assertIn(f"{sum(wins[6:])}/14", DOC)
        self.assertIn(f"+{display(median(changes[6:]), 2)} %", DOC)
        self.assertIn(f"**{display(median(changes), 2)} %**", DOC)
        self.assertIn(f"{sum(wins)}/20 paires, dont {sum(wins[::2])}/10", DOC)
        self.assertIn(f"{sum(wins[1::2])}/10 quand il passe en second", DOC)
        for column, (unit, digits) in enumerate(((1000, 3), (1, 3), (1, 3), (1, 0)), 2):
            old, new = (display(median(row[column] for row in series) / unit, digits)
                        for series in values.values())
            self.assertIn(f"| {old} | {new} |", DOC)
            if column == 2:
                for path in (HERE.parents[4] / "README.md", HERE.parents[2] / "README.md"):
                    self.assertIn(f"{new} s", path.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
