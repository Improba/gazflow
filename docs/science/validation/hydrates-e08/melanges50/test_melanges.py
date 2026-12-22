"""Numerical checks do not require the SRD 156 cache."""
from dataclasses import replace
from decimal import Decimal
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import os
import unittest

from melanges import (HERE, HIGH, LOW, Point, blend, diagnostics, e08, evaluate, extract,
                      inverse, pressure, run, sensitivity, shared_rows)


class NumericalTests(unittest.TestCase):
    def setUp(self):
        self.x = Point(1, 278, .10, 3500, 10, .2)

    def test_components_and_reciprocal_rule_in_kpa(self):
        self.assertAlmostEqual(blend(4000, 2000, .25), 3200)
        t = Decimal("280.3")
        # Independent decimal evaluation of the reciprocal, Table 1, H-Lw-V.
        m = (Decimal("8533.80") / t - Decimal("38.9803")).exp()
        c = (Decimal("10245.010") / t - Decimal("44.5776")).exp()
        for y in map(Decimal, ("0", ".35", "1")):
            expected = 1 / (m * (1 - y) + c * y)
            self.assertAlmostEqual(pressure(float(t), float(y)), float(expected), places=9)

    def test_temperature_and_composition_domains(self):
        for t in (LOW - .01, HIGH, float("nan")):
            with self.assertRaises(ValueError):
                pressure(t, .5)
        for y in (True, float("inf"), -.01, 1.01):
            with self.assertRaises(ValueError):
                pressure(280, y)
        with self.assertRaises(ValueError):
            sensitivity(self.x, .21)
        with self.assertRaises(ValueError):
            inverse(False, .2)

    def test_inverse_has_no_extrapolation(self):
        for y in (0, .05, .6, 1):
            self.assertIsNone(inverse(pressure(LOW, y) - .01, y))
            self.assertIsNone(inverse(1e5, y))
            for t in (LOW, 278.0, HIGH - .001):
                self.assertAlmostEqual(inverse(pressure(t, y), y), t, places=10)

    def test_pressure_sensitivity_includes_both_axes_and_composition(self):
        a, b = sensitivity(self.x, .01)
        self.assertAlmostEqual(a, pressure(277.9, .21) - 3510)
        self.assertAlmostEqual(b, pressure(278.1, .19) - 3490)
        nominal = pressure(278, .2) - 3500
        self.assertLess(a, nominal)
        self.assertLess(nominal, b)

    def test_anchors_require_identical_temperature(self):
        m = replace(self.x, y=0, p=4000)
        c = replace(self.x, y=1, p=2000)
        a, b = sensitivity(self.x, .01, (m, c))
        self.assertAlmostEqual(a, blend(3990, 1990, .21) - 3510)
        self.assertAlmostEqual(b, blend(4010, 2010, .19) - 3490)
        for anchors in ((c, m), (m, replace(c, t=277.99))):
            with self.assertRaises(ValueError):
                sensitivity(self.x, .01, anchors)

    def test_shared_rows_require_exact_composition_and_unique_match(self):
        self.assertEqual(shared_rows([self.x], [replace(self.x, row=9)]), [1])
        for primary in ([self.x, self.x], [replace(self.x, y=.21)]):
            with self.assertRaises(ValueError):
                shared_rows(primary, [self.x])

    def test_real_diagnostic_refuses_even_at_temperature_edges(self):
        model = e08.Model((e08.Point(1, 3e6, 1, LOW, .01),
                           e08.Point(2, 4e6, 1, 284, .01)), ())
        self.assertEqual(diagnostics(self.x, model)["composition"], "unsupported_composition")
        for t, reason in ((LOW, "low_T"), (HIGH - .1, "high_T")):
            result = evaluate(replace(self.x, t=t), model)
            self.assertEqual(result["excluded"], reason)
            self.assertNotIn("error_kpa", result)
            self.assertEqual(result["composition"], "unsupported_composition")

    def test_protocol_and_cache_integrity(self):
        sha, name = (HERE / "protocole.sha256").read_text().split()
        self.assertEqual(sha, sha256((HERE / name).read_bytes()).hexdigest())
        with TemporaryDirectory() as root:
            with self.assertRaises(FileNotFoundError):
                run(Path(root))
            (Path(root) / "dataset_jsons.json").write_text("[]")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                run(Path(root))

    def test_extract_rejects_non_gas_basis(self):
        fraction = dict(cid=66, phase="G", sname="carbon dioxide", cmpvcode="XF",
                        value=.2, uncert=None)
        row = dict(GHProp=None, GHComposition=[fraction], temperature=278, temp_uncert=.01,
                   pressure=3500, press_uncert=5)
        dataset = dict(dsetid=10, refid=8, GHTP=[row] * 31, GHPhaseList=["G", "A", "GH"],
                       GHSample=[dict(cid=i, preferred_name=n) for i, n in (
                           (4, "water"), (15, "methane"), (66, "carbon dioxide"))])
        ref = dict(refid=8, author_list=[dict(fullnm="Ohgaki, test")])
        self.assertEqual(extract(dataset, ref)[0], replace(self.x, dt=.01, dp=5))
        for change in (dict(phase="GH"), dict(cmpvcode="mass"), dict(cid=15), dict(value=True)):
            row["GHComposition"] = [{**fraction, **change}]
            with self.assertRaises(ValueError):
                extract(dataset, ref)

    def test_published_counts_and_error_directions(self):
        report = json.loads((HERE / "resultats.json").read_text())
        self.assertEqual(len(set(report["rows_970_in_337"])), 16)
        for key, total, used, forced in (("10", 29, 29, 19), ("337", 19, 14, 8)):
            data = report["experiments"][key]
            mix = [r for r in data["rows"] if r["kind"] == "mixture"]
            self.assertEqual(len(mix), total)
            self.assertEqual(sum(r["forced_ch4"] == "above_boundary" for r in mix), forced)
            self.assertTrue(all(r["composition"] == "unsupported_composition" for r in mix))
            paired = [r for r in mix if "error_kpa" in r]
            self.assertEqual(len(paired), used)
            self.assertTrue(all(r["error_kpa"] * r["error_k"] < 0 for r in paired))
            if key == "10":
                self.assertTrue(all(r["anchored_stress_kpa"][0] > 0 for r in paired))

    @unittest.skipUnless(os.environ.get("E08_CACHE"), "two SRD 156 files required")
    def test_frozen_experiments(self):
        output = run(Path(os.environ["E08_CACHE"]))
        self.assertEqual(output, json.loads((HERE / "resultats.json").read_text()))


if __name__ == "__main__":
    unittest.main()
