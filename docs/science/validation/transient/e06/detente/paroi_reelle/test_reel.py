"""Contrôles du solveur et relecture indépendante des moyennes du rapport."""

import csv
import json
import unittest

import CoolProp as cp
import numpy as np

import etude as study
import lois
from etude import eu, prev


class Tube(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.exe = cls.enterClassContext(lois.executable())
        cls.tables = {law: lois.table(law, lois.FINE) for law in (*study.LAWS, "ideal")}

    def test_derivative(self):
        for law, tab in self.tables.items():
            r, e = 48.26, 176423.
            p, c = lois.evaluate(self.exe, tab, [(r, e)])[0]
            dr = 1e-4
            de = p * dr / r**2
            plus, minus = lois.evaluate(self.exe, tab, [(r+dr, e+de), (r-dr, e-de)])
            self.assertAlmostEqual((plus[0]-minus[0])/(2*dr*c*c), 1., places=8)
            if law != "ideal":
                gas = cp.AbstractState(law, "Nitrogen")
                gas.update(cp.DmassUmass_INPUTS, r, e)
                self.assertAlmostEqual(p/gas.p(), 1., places=6)
                self.assertAlmostEqual(c/gas.speed_sound(), 1., places=6)

    def test_sonic_from_motion(self):
        # Contrôle direct de l'isentropie et intégration de dp/(rho*c) en pression.
        for law in study.LAWS:
            gas = cp.AbstractState(law, "Nitrogen")
            gas.update(cp.PT_INPUTS, 2.6e6, 236.)
            p, s = gas.p(), gas.smass()
            v = -.47 * gas.speed_sound()
            start = lois.raw(gas.rhomass(), v, gas.umass())
            r, vs, e, ps = lois.call(self.exe, "sonic", self.tables[law], start)
            gas.update(cp.DmassUmass_INPUTS, r, e)
            self.assertAlmostEqual(gas.smass(), s, delta=1e-4)
            self.assertAlmostEqual(gas.p(), ps, delta=.1)
            self.assertAlmostEqual(gas.speed_sound(), -vs, delta=1e-4)
            points, weights = np.polynomial.legendre.leggauss(12)
            delta = 0.
            for x, weight in zip(points, weights, strict=True):
                gas.update(cp.PSmass_INPUTS, ps+(x+1)*(p-ps)/2, s)
                delta += weight * (p-ps) / (2*gas.rhomass()*gas.speed_sound())
            self.assertAlmostEqual(v-delta, vs, delta=1e-4)

    def test_ideal_outlet(self):
        for v in (0., -30., -250.):
            r, e = lois.initial("ideal", eu.P0)
            z = lois.call(self.exe, "sonic", self.tables["ideal"], lois.raw(r, v, e))
            np.testing.assert_allclose(z[[0, 1, 3]], eu.outlet(r, v, eu.P0), rtol=1e-7)

    def test_reject(self):
        tab = self.tables["HEOS"]
        for r, e in [(1., 150000.), (65., 254000.)]:
            with self.assertRaisesRegex(ValueError, "hors table"):
                lois.evaluate(self.exe, tab, [(r, e)])
        with self.assertRaisesRegex(ValueError, "subsonique"):
            lois.call(self.exe, "sonic", tab, lois.raw(60., -500., 200000.))
        with self.assertRaisesRegex(ValueError, "contre-pression"):
            lois.call(self.exe, "sonic", tab, lois.raw(2.3, -232., 117000.))
        rest = lois.initial("HEOS", eu.P0)
        for f, pos in ((-.01, [.08]), (.01, [-.1])):
            with self.assertRaises(ValueError):
                study.solve(self.exe, tab, rest, pos, 512, f, .002)

    def test_short_run(self):
        for law in study.LAWS:
            for f in prev.FACTORS:
                t, p, b = study.solve(self.exe, self.tables[law], lois.initial(law, eu.P0),
                                      [.08, 20.], 512, f, .002)
                h = eu.first_hits(t, p, eu.P0-2e6)
                self.assertTrue(0 < h[0] < .002)
                self.assertEqual(h[1], np.inf)
                self.assertLess(b["boundary"]["kg"], 0)
                self.assertEqual(b["wall"]["kg_m_s"] > 0, bool(f))
                self.assertEqual(b["wall"]["j"], 0.)


class Archive(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data, _, cls.ref, _ = study.inputs()
        cls.report = json.loads((lois.HERE / "resultats.json").read_text())

    def test_campaign(self):
        report = self.report
        self.assertEqual(report["protocol_sha256"], study.PROTOCOL)
        self.assertEqual(report["sources"], study.SEALS)
        self.assertEqual(report["targets"], prev.NAMES[1:])
        self.assertEqual(report["time_s"], eu.END)
        expected = [(law, p, f, n) for law in study.LAWS for p in prev.PRESSURES
                    for f in prev.FACTORS for n in prev.GRIDS]
        expected.extend(("ideal", eu.P0, f, prev.GRIDS[-1]) for f in prev.FACTORS)
        self.assertEqual([(c["law"], c["initial_pa"], c["darcy"], c["cells"])
                          for c in report["cases"]], expected)
        self.assertEqual(len(report["tables"]), 4)
        for test in report["tables"]:
            self.assertEqual(test["samples"], 2 * np.prod(test["intervals"]))
            if test["intervals"][0] == lois.FINE:
                self.assertLess(max(test["max_relative_pressure"], test["max_relative_sound"]), 1e-5)
        self.assertEqual(len(report["sonic"]), 5)
        for sonic in report["sonic"]:
            ref = self.ref[sonic["law"], sonic["initial_pa"]]
            self.assertAlmostEqual(sonic["critical_pa"], ref["critical_pa"], delta=1.)

    def test_balances(self):
        for case in self.report["cases"]:
            for name in ("balance", "coarse_balance"):
                if name == "coarse_balance" and case["cells"] != prev.GRIDS[0]:
                    continue
                b = case[name]
                self.assertGreater(b["min_exit_pa"], eu.BACK)
                self.assertLessEqual(b["max_cfl"], eu.CFL)
                self.assertEqual(b["wall"]["kg_m_s"] > 0, bool(case["darcy"]))
                for unit in study.UNITS:
                    flux = b["boundary"][unit]
                    self.assertLess(abs(b["residual"][unit] / flux), 1e-10)
                    recomputed = b["final"][unit] - b["initial"][unit] - b["wall"][unit]
                    self.assertAlmostEqual(recomputed / flux, 1., places=7)
            if not case["darcy"]:
                ref = self.ref[case["law"], case["initial_pa"]]
                b = case["balance"]
                for i, unit in enumerate(study.UNITS):
                    delta = b["boundary"][unit] - case["boundary_minus_exact"][unit]
                    self.assertAlmostEqual(delta / ref["boundary"][i], 1., places=8)

    def test_scores(self):
        fine = []
        for case in self.report["cases"]:
            self.assertEqual(sum(case["counts"].values()), 55)
            if case["cells"] != prev.GRIDS[-1]:
                continue
            rows = study.archived_rows(self.data, case["levels"])
            for i, group in enumerate([case, *case["levels"]]):
                sample = rows[11*(i-1):11*i] if i else rows
                for key, value in prev.summary(sample).items():
                    if key.endswith("_us"):
                        self.assertAlmostEqual(group[key], value, delta=.001)
                    else:
                        self.assertEqual(group[key], value)
            if case["law"] != "ideal":
                fine.append(case)
        verdicts = [study.controlled_comparison(*fine[i:i+2]) for i in range(0, len(fine), 2)]
        self.assertEqual(self.report["comparisons"], verdicts)

    def test_refinement(self):
        with (lois.HERE / "raffinement.csv").open(newline="") as stream:
            rows = list(csv.DictReader(stream))
        expected = [(law, p, n) for law in study.LAWS for p in prev.PRESSURES for n in prev.GRIDS]
        for r, (law, p, n) in zip(rows, expected, strict=True):
            self.assertEqual((r["law"], float(r["initial_pa"]), int(r["cells"])), (law, p, n))
            fine = [c for c in self.report["cases"] if c["law"] == law and
                    c["initial_pa"] == p and c["cells"] == prev.GRIDS[-1]]
            for i, drop in enumerate((2, 5)):
                a, b = [c["levels"][i]["paired_mae_us"] for c in fine]
                delta = float(r[f"delta_mae_{drop}_us"])
                self.assertGreater(delta * (b-a), 0)
                if n == prev.GRIDS[-1]:
                    self.assertAlmostEqual(delta, b-a, delta=.001)

    def test_published_delays(self):
        note = (lois.HERE / "README.md").read_text()
        for case in self.report["cases"]:
            if case["cells"] != prev.GRIDS[-1] or case["law"] == "ideal":
                continue
            cols = [f'{case["initial_pa"]/1e6:.2f}', case["law"], "0,010" if case["darcy"] else "0"]
            cols.extend(f'{case[key]/1000:.3f}'
                        for key in ("clipped_mae_us", "paired_mae_us", "paired_bias_us"))
            cols.append(str(case["counts"]["observation_censored"]))
            cols.append(f'{case["before_lower"]} / {case["after_upper"]}')
            line = " | ".join(cols).replace(".", ",").replace("-", "−")
            self.assertIn(f"| {line} |", note)


if __name__ == "__main__":
    unittest.main()
