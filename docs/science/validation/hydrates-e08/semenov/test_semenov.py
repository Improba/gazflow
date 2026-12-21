"""Numerical and external checks for the Semenov comparison."""
from itertools import product
import json
import os
from pathlib import Path
import tempfile
import unittest

from semenov import HERE, e08, observations, report, sensitivity


class Comparison(unittest.TestCase):
    def test_sensitivity_against_all_corners(self):
        a = e08.Point(1, 200, 3, 5, 0.1)
        b = e08.Point(2, 400, 6, 8, 0.2)
        x = e08.Point(3, 300, 5, 7, 0.3)
        corners = []
        for u, v, w, i, j, k in product((-1, 1), repeat=6):
            p, q, r = a.p + u * a.up, b.p + v * b.up, x.p + w * x.up
            t, s, y = a.t + i * a.ut, b.t + j * b.ut, x.t + k * x.ut
            corners.append(t + (s - t) * (r - p) / (q - p) - y)
        low, high = sensitivity(e08.bracket((a, b), x.p, x.up), x)
        self.assertAlmostEqual(low, min(corners))
        self.assertAlmostEqual(high, max(corners))

    def test_reject_crossing_a_knot(self):
        points = tuple(e08.Point(i, i * 100, 1, i, 0.1) for i in range(1, 4))
        with self.assertRaises(ValueError):
            sensitivity(e08.bracket(points, 200, 1), points[1])

    def test_reject_unverified_xml(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "PMC10877679.1.xml").write_text("<article/>")
            with self.assertRaisesRegex(ValueError, "unexpected XML"):
                observations(Path(folder))

    @unittest.skipUnless(os.getenv("E08_XML") and os.getenv("E08_CACHE"), "external archives")
    def test_external_replay(self):
        folder = Path(os.environ["E08_XML"])
        cache = Path(os.environ["E08_CACHE"])
        points, matches = observations(folder)
        self.assertEqual(matches, [3, 4, 5, 6, 7])
        self.assertEqual((len(points), points[0].up, points[0].ut), (12, 20_000, 0.1))
        self.assertTrue(all(2_000_000 < x.p < 15_000_000 for x in points))
        result = report(cache, folder)
        self.assertEqual(result, json.loads((HERE / "comparaison.json").read_text()))
        summary = result["comparison_before_exclusions"]
        self.assertEqual(summary["outside_rows"], list(range(7, 13)))
        self.assertEqual(summary["incompatible_rows"], [])
        details = result["details"]
        self.assertEqual([x["row"] for x in details], list(range(1, 7)))
        self.assertEqual([x["row"] for x in details if x["liquid_dew_separation_impossible"]], [6])
        for x in details:
            self.assertFalse(x["touches_exclusion"])
            lo, hi = x["sensitivity_k"]
            self.assertLess(lo, x["residual_k"])
            self.assertLess(x["residual_k"], 0)
            self.assertGreater(hi, 0)


if __name__ == "__main__":
    unittest.main()
