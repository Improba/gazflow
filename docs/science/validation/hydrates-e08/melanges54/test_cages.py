"""Physical identities, adversarial input and independent SRD 156 replay."""
from hashlib import sha256
from dataclasses import replace
from math import exp, log, sqrt
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import os
import unittest

import confirmation
import confrontation as trial
import mixture as mix


class Cages(unittest.TestCase):
    def test_fugacities_by_helmholtz_derivative(self):
        # Independent dimensional PR implementation, L, kPa and mol.
        # Solve for molar volume directly, then differentiate A^res at V,T.
        r, t, p = mix.R, 280.3, 3800.

        def coefficients(m, c):
            params = ((190.564, 4599.2, 0.01142), (304.1282, 7377.3, 0.22394))
            a, b = [], []
            for tc, pc, w in params:
                k = .37464 + 1.54226*w - .26992*w*w
                a.append(.45724*(r*tc)**2/pc * (1+k*(1-sqrt(t/tc)))**2)
                b.append(.07780*r*tc/pc)
            n = m + c
            return ((a[0]*m*m + a[1]*c*c + 2*m*c*.9081*sqrt(a[0]*a[1]))/n**2,
                    (m*b[0]+c*b[1])/n)

        for co2 in (.01, .37, .98):
            ch4 = 1-co2
            a, b = coefficients(ch4, co2)
            lo, hi = .5*r*t/p, r*t/p
            for _ in range(60):
                v = (lo+hi)/2
                if r*t/(v-b) - a/(v*(v+b)+b*(v-b)) > p:
                    lo = v
                else:
                    hi = v

            def helmholtz(m, c):
                a, b = coefficients(m, c)
                volume = v/(m+c)
                q = (volume+b*(1+sqrt(2)))/(volume+b*(1-sqrt(2)))
                return (m+c)*(-log(1-b/volume)-a*log(q)/(2*sqrt(2)*b*r*t))

            eps = 1e-5
            fm, fc = mix.fugacities(t, p, co2)
            for dm, dc, y, f in ((eps, 0, ch4, fm), (0, eps, co2, fc)):
                slope = (helmholtz(ch4+dm, co2+dc)-helmholtz(ch4-dm, co2-dc))/(2*eps)
                self.assertAlmostEqual(f, y*r*t/v * exp(slope), delta=2e-6)

    def test_water_integral_and_ideal_solution(self):
        t0, p = 273.15, 3500
        for t in (273.49, 280.3, 282.99):
            h = (t-t0)/2000
            integral = 0.
            for i in range(2000):
                dt = (i+.5)*h
                integral += h*(-4622 - 38.13*dt + .0705*dt**2)/(t0+dt)**2
            expected = (1264/t0 - integral + p*1000*4.6e-6/t)/mix.R
            self.assertAlmostEqual(mix._water(t, p, 0, 0), expected, places=10)
            self.assertGreater(mix._water(t, p, p, 0), expected)
            self.assertGreater(mix._water(t, p, 0, p), mix._water(t, p, p, 0))

    def test_pure_anchors_are_preserved(self):
        anchors = 5460., 3040.
        for i, p in enumerate(anchors):
            self.assertAlmostEqual(mix.pressure(280.3, i, anchors), p, places=8)
        for t in (mix.LOW, 278., 282.99):
            for i in (0, 1):
                self.assertAlmostEqual(trial.pressure("cages_holder", t, i),
                                       trial.old.pressure(t, i), places=8)

    def test_inverse_and_monotonicity_sample(self):
        for method in ("cages", "cages_holder"):
            for y in (0, .1, .5, .9, 1):
                pressures = [trial.pressure(method, t, y)
                             for t in (mix.LOW, 275., 278., 281., 282.99)]
                self.assertTrue(all(a < b for a, b in zip(pressures, pressures[1:])))
                self.assertAlmostEqual(trial.inverse(method, pressures[2], y), 278, places=8)
                self.assertIsNone(trial.inverse(method, pressures[0]-1, y))
                self.assertIsNone(trial.inverse(method, 9000, y))

    def test_no_dense_root_or_extrapolation(self):
        for t, p, y in ((275, 8000, 1), (mix.HIGH, 2000, .2), (mix.LOW-.01, 2000, .2),
                        (280, 2e6, .2), (True, 3000, .2), (278, 3000, True),
                        (280, 2000, 1.1), (278, 2000, -.01), (278, float("nan"), .1)):
            with self.assertRaises(ValueError):
                mix.fugacities(t, p, y)

    def test_archived_gas_fraction_and_inversion(self):
        frac = dict(phase="G", cid=15, sname="methane", cmpvcode="XF", uncert=None, value=.8756)
        row = dict(GHProp=None, GHComposition=[frac], temperature=278.3, temp_uncert=.1,
                   pressure=3400, press_uncert=.25)
        d = dict(dsetid=547, refid=161, GHTP=[row]*4, GHPhaseList=["G", "A", "GH"],
                 GHSample=[dict(cid=i, preferred_name=n) for i, n in (
                     (4, "water"), (15, "methane"), (66, "carbon dioxide"))])
        ref = dict(refid=161, author_list=[dict(fullnm="Servio, test")])
        self.assertAlmostEqual(trial.extract(d, ref)[0].y, .1244)
        for change in (dict(phase="GH"), dict(cmpvcode="mass"), dict(cid=66), dict(value=True)):
            row["GHComposition"] = [{**frac, **change}]
            with self.assertRaises(ValueError):
                trial.extract(d, ref)

    def test_protocol_and_cache(self):
        for filename in ("protocole.sha256", "confirmation.sha256"):
            for line in (trial.HERE / filename).read_text().splitlines():
                digest, name = line.split()
                self.assertEqual(sha256((trial.HERE / name).read_bytes()).hexdigest(), digest)
        with TemporaryDirectory() as root:
            with self.assertRaises(FileNotFoundError):
                trial.load(Path(root))
            (Path(root) / "dataset_jsons.json").write_text("[]")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                trial.load(Path(root))

    def test_both_improvements_and_regressions_reported(self):
        report = json.loads((trial.HERE / "resultats.json").read_text())
        self.assertEqual(len(set(report["rows_970_in_337"])), 16)
        for author, n, gain in (("Ohgaki", 29, True), ("Seo", 14, False),
                                ("Unruh", 12, False), ("Servio", 14, True)):
            summary = report["experiments"][author]["mixture"]
            for method in trial.METHODS:
                self.assertEqual(summary[method]["error_kpa"]["n"], n)
            self.assertEqual(summary["cages"]["error_kpa"]["mae"] <
                             summary["harmonic"]["error_kpa"]["mae"], gain)
        first = report["experiments"]["Ohgaki"]["mixture"]
        self.assertEqual(first["cages_holder"]["corner_signs"], {"high": 27, "both": 2})
        self.assertEqual(first["harmonic"]["corner_signs"], {"high": 29})

    def test_independent_table_and_feed_substitution(self):
        report = confirmation.run()
        self.assertEqual(report, json.loads((trial.HERE / "confirmation.json").read_text()))
        for key in ("equilibrium", "feed_substitution"):
            summary = report[key]["mixture"]
            self.assertEqual(summary["excluded"], {"high_T": 3})
            self.assertEqual(summary["cages"]["error_kpa"]["n"], 12)
        actual = report["equilibrium"]
        rows = [r for r in actual["rows"] if "cages" in r]
        self.assertEqual([r["row"] for r in actual["rows"] if "excluded" in r], [1, 2, 5])
        self.assertTrue(all(r["cages"]["corners_kpa"][1] < -90.21 for r in rows))
        mae = actual["mixture"]["cages"]["error_kpa"]["mae"]
        self.assertLess(mae, actual["mixture"]["harmonic"]["error_kpa"]["mae"])
        self.assertGreater(report["feed_substitution"]["mixture"]["cages"]["error_kpa"]["mae"],
                           2*mae)

    @unittest.skipUnless(os.environ.get("E08_CACHE"), "two SRD 156 files required")
    def test_conflicting_order_between_publications(self):
        # Exploratory common perturbations, not reported uncertainties.
        series = trial.load(Path(os.environ["E08_CACHE"]))
        cold, warm = series[425][1], series[548][8]
        self.assertAlmostEqual(warm.t - cold.t - 2*.1, .4)
        self.assertAlmostEqual(cold.y - warm.y - 2*.01, .0192)
        self.assertEqual(cold.p - warm.p - 2*35, 90)

    @unittest.skipUnless(os.environ.get("E08_CACHE"), "two SRD 156 files required")
    def test_frozen_experiments_and_refusal(self):
        cache = Path(os.environ["E08_CACHE"])
        report = trial.run(cache)
        self.assertEqual(report, json.loads((trial.HERE / "resultats.json").read_text()))
        model, _ = trial.e08.load(cache)
        series = trial.load(cache)
        # Isolate the refusal with a synthetic dew point and common positive
        # widths even when the publication provides none.
        points = [x for keys in trial.GROUPS.values() for key in keys
                  for x in series[key] if x.kind == "mixture"]
        points.extend(trial.old.Point(i, t, .1, p*1000, 35, y/100)
                      for i, (_, p, t, y) in enumerate(confirmation.MEASUREMENTS, 1))
        self.assertEqual(len(points), 97)
        for point in points:
            response = trial.old.diagnostics(replace(point, dp=35, dt=.1), model)
            self.assertEqual(response["composition"], "unsupported_composition")


if __name__ == "__main__":
    unittest.main()
