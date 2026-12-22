"""Contrôles rapides sans dépendance de simulation, sur les résultats archivés."""
from math import fsum, isclose, nan
import json
import unittest

from analyse import compare, front, predictions, score
from simuler import CASES, HERE, L, MEASURES, NAMES, RULES, observations


class Wall(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = json.loads((HERE / "resultats.json").read_bytes())
        cls.cases = cls.report["cases"]
        cls.channels = observations()

    def test_schedule(self):
        self.assertEqual(self.report["protocol_sha256"], RULES)
        self.assertEqual(self.report["observations_sha256"], MEASURES)
        self.assertEqual([(r["cells"], r["model"], r["layers"]) for r in self.cases], CASES)
        self.assertAlmostEqual(front(120), 0.)
        x = [front(i) for i in range(70, 121)]
        self.assertTrue(all(0 <= b < a <= L for a, b in zip(x, x[1:])))
        after = sum(a <= line["distance_m"] for a in x for line in self.channels.values())
        self.assertEqual(after, 189)
        for r in self.cases:
            for metrics in r["metrics"].values():
                self.assertEqual(metrics["total"]["count"], 816)
                self.assertEqual(metrics["after"]["count"], after)

    def test_balances(self):
        for r in self.cases:
            self.assertTrue(0 < r["max_cfl"] <= 0.45)
            self.assertGreater(r["min_exit_pa"], 1e5)
            self.assertTrue(0 < r["final"][0] < r["initial"][0])
            self.assertEqual(r["wall"][0], 0.)
            for first, last, flux, source, residual in zip(
                    r["initial"], r["final"], r["boundary"], r["wall"], r["gas_residual"], strict=True):
                self.assertEqual(last - first - flux - source, residual)
                self.assertLess(abs(residual), 1e-10*abs(flux))
            if r["layers"]:
                heat = r["wall"][2]
                self.assertGreater(heat, 0)
                self.assertTrue(isclose(-r["steel_change_j"], heat, rel_tol=1e-9))
                self.assertLess(abs(r["joint_error_j"]), 1e-9*heat)
                self.assertLess(r["min_change_k"], 0)
            else:
                self.assertEqual(r["wall"][2], 0.)
            self.assertEqual(r["wall"][1] == 0., r["model"] == "libre")

    def test_weighting_and_intergrid_errors(self):
        fine = [r for r in self.cases if "by_sensor" in r]
        self.assertEqual(len(fine), 3)
        for r in fine:
            self.assertEqual(set(r["metrics"]), {"0", "-1000", "1000"})
            self.assertEqual(list(r["by_sensor"]), NAMES)
            for key, summary in r["metrics"]["0"].items():
                lines = [row[key] for row in r["by_sensor"].values()]
                for field in ("mae_bar", "bias_bar"):
                    weighted = sum(x["count"]*x[field] for x in lines)/summary["count"]
                    self.assertLessEqual(abs(weighted - summary[field]), 1.01e-6)
                self.assertEqual(abs(summary["peak_bar"]), max(abs(x["peak_bar"]) for x in lines))
        self.assertEqual(len(self.report["convergence"]), 8)
        for diff in self.report["convergence"]:
            self.assertEqual(diff["count"], 816)
            self.assertTrue(0 < diff["mae_bar"] <= abs(diff["peak_bar"]))

    def test_steel_drops_reproduce_published_scores(self):
        steel, = (r for r in self.cases
                  if (r["model"], r["cells"], r["layers"]) == ("acier", 2048, 32))
        drops = self.report["steel_drops_bar"]
        self.assertEqual(list(drops), NAMES)
        for row in drops.values():
            self.assertEqual(len(row), 51)
            self.assertTrue(all(0 <= v < 51.3 and v == round(v, 9) for v in row))

        def verify(rows, summary):
            for group, stats in summary.items():
                points = [(name, i, e) for name, i, e in rows
                          if group == "total" or self.channels[name]["distance_m"] >= front(i)]
                count = len(points)
                name, index, peak = max(points, key=lambda x: abs(x[2]))
                self.assertEqual((stats["count"], stats["peak_sensor"], stats["peak_index"]),
                                 (count, name, index))
                self.assertEqual(stats["peak_bar"], round(peak, 6))
                self.assertEqual(stats["bias_bar"], round(fsum(e for _, _, e in points)/count, 6))
                self.assertEqual(stats["mae_bar"], round(fsum(abs(e) for _, _, e in points)/count, 6))

        for shift in ("-1000", "0", "1000"):
            rows = []
            for name in NAMES:
                obs = self.channels[name]["drops_bar"][shift]
                series = [(name, i, value - measured)
                          for i, (value, measured) in enumerate(zip(drops[name], obs, strict=True), 70)]
                if shift == "0":
                    verify(series, steel["by_sensor"][name])
                rows.extend(series)
            verify(rows, steel["metrics"][shift])

    def test_pairing_and_signed_peak(self):
        errors = {("PT201", 71): -4., ("PT202", 70): 2.}
        stats = score(errors)
        self.assertEqual(stats["mae_bar"], 3.)
        self.assertEqual(stats["bias_bar"], -1.)
        self.assertEqual(stats["peak_bar"], -4.)
        self.assertEqual(stats["peak_sensor"], "PT201")
        reference = {key: 3. for key in errors}
        self.assertEqual(compare(errors, reference), dict(count=2, improved=1, worsened=1))
        with self.assertRaises(ValueError):
            compare(errors, {})
        with self.assertRaises(ValueError):
            score({("PT201", 75): nan})
        with self.assertRaises(ValueError):
            predictions([[0.]*51]*15)
        with self.assertRaises(ValueError):
            front(69)


if __name__ == "__main__":
    unittest.main()
