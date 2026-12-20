"""Contrôles du témoin de paroi et relecture des résultats sans classeur."""

import json
import os
from pathlib import Path
import unittest
from unittest.mock import patch

import numpy as np

import euler as eu
import paroi as study


DATA = Path(os.environ.get("DELAIS_JSON", study.DATA))
REPORT = study.HERE / "resultats.json"


class Physics(unittest.TestCase):
    def test_sonic_from_rest(self):
        rho0 = eu.P0 / eu.RT
        rho, v, p = eu.outlet(rho0, 0., eu.P0)
        self.assertAlmostEqual(rho / rho0, (5/6)**5)
        self.assertAlmostEqual(v / eu.C0, -5/6)
        self.assertAlmostEqual(p / eu.P0, (5/6)**7)
        self.assertAlmostEqual(rho * v**2 / p, 1.4)
        flux = eu.state_flux(rho, v, p)[1]
        released = study.reference_flux()
        for idx, field in [(0, "kg"), (2, "j")]:
            self.assertAlmostEqual(released[field] / (-eu.AREA * eu.END * flux[idx]), 1.)

    def test_reject(self):
        for v, p in [(-400., eu.P0), (0., eu.BACK)]:
            with self.assertRaises(ValueError):
                eu.outlet(eu.P0 / eu.RT, v, p)
        with self.assertRaises(ValueError):
            eu.primitive(np.array([[1.], [2.], [1.]]))
        with self.assertRaises(ValueError):
            eu.brake(np.ones((3, 2)), np.ones(2), 0.1, -0.01)
        with self.assertRaises(ValueError):
            study.sealed(DATA, "0" * 64)

    def test_stationary_wall_and_linear_field(self):
        dx = np.array([.01, .02, .03, .04])
        x = dx.cumsum() - dx / 2
        w = np.array([1 + x, -2 * x, 2 + x])
        left, right = eu.faces(w, dx, np.diff(x))
        np.testing.assert_allclose(left[:, 1], right[:, 1])
        state = eu.state_flux(eu.P0 / eu.RT * np.ones(4), np.zeros(4), eu.P0 * np.ones(4))[0]
        flux = eu.fluxes(state, dx, np.diff(x))[0]
        np.testing.assert_allclose(flux[:, -1], [0, eu.P0, 0])

    def test_adiabatic_friction(self):
        state = np.array([[2., 2., 2.], [20., 0., -20.], [200., 200., 200.]])
        old = state.copy()
        dx = np.array([.1, .2, .3])
        impulse = eu.brake(state, dx, 2 * eu.D / (.01 * 10), .01)
        np.testing.assert_allclose(state[1], old[1] / 2)
        np.testing.assert_equal(state[[0, 2]], old[[0, 2]])
        self.assertAlmostEqual(impulse, 2.)
        np.testing.assert_array_less(eu.primitive(old)[2, ::2], eu.primitive(state)[2, ::2])

    @patch.object(eu, "END", 0.002)
    def test_short_run(self):
        for darcy in study.FACTORS:
            times, pressure, b = eu.solve(512, darcy, np.array([.08, 20.]))
            hits = eu.first_hits(times, pressure, eu.P0 - 20e5)
            self.assertTrue(0 < hits[0] < eu.END)
            self.assertEqual(hits[1], np.inf)
            self.assertLess(b["boundary"]["kg"], 0)
            self.assertEqual(b["wall"]["kg_m_s"] > 0, bool(darcy))
            for unit in ["kg", "kg_m_s", "j"]:
                self.assertLess(abs(b["residual"][unit] / b["boundary"][unit]), 1e-10)


class Observations(unittest.TestCase):
    def test_crossings(self):
        pressure = np.array([[9., 10.], [7., 9.], [10., 9.], [6., 9.]])
        times = np.arange(4.)
        np.testing.assert_equal(eu.first_hits(times, pressure, 8), [.5, np.inf])
        np.testing.assert_equal(eu.first_hits(times, pressure, 7), [1., np.inf])

    def test_window(self):
        ref = dict(time_us=1., sensitivity_us=[0., 2.])
        seen = dict(time_us=10., sensitivity_us=[9., 11.])
        missing = dict(time_us=None, sensitivity_us=[12., None])
        for delay, target, kind, err in (
                (11., seen, "paired", 2.), (np.inf, seen, "model_censored", 2.),
                (11., missing, "observation_censored", 0.),
                (np.inf, missing, "both_censored", 0.)):
            record = study.compare(ref, target, delay, 12.)
            self.assertEqual((record["kind"], record["error_us"]), (kind, err))
        data, positions = study.inputs(DATA)
        hits = study.exact(positions, eu.P0)
        hits[0, 0] = 2e-3
        with self.assertRaises(ValueError):
            study.score(data, hits)

    def test_exact_vs_trajet(self):
        data, positions = study.inputs(DATA)
        for p0 in study.PRESSURES:
            expected = next(row for row in data["summary"]
                            if row["law"] == "ideal" and row["initial_pa"] == p0)
            score = study.summary(study.score(data, study.exact(positions, p0)))
            for key, value in score.items():
                if key.endswith("_us"):
                    self.assertAlmostEqual(value, expected[key], places=5)
                else:
                    self.assertEqual(value, expected[key])

    def test_archive(self):
        report = json.loads(REPORT.read_text())
        data, _ = study.inputs(DATA)
        self.assertEqual(report["protocol_sha256"], study.PROTOCOL)
        self.assertEqual(report["delais_sha256"], study.DIGEST)
        self.assertEqual(report["targets"], study.NAMES[1:])
        self.assertEqual([(case["darcy"], case["cells"]) for case in report["cases"]],
                         [(f, n) for f in study.FACTORS for n in study.GRIDS])
        for case in report["cases"]:
            b = case["balance_5130000_pa"]
            self.assertLessEqual(b["cfl_bound"], eu.CFL)
            self.assertGreater(b["min_exit_pa"], eu.BACK)
            self.assertEqual(b["wall"]["kg_m_s"] > 0, bool(case["darcy"]))
            for unit in ["kg", "kg_m_s", "j"]:
                scale = abs(b["boundary"][unit])
                self.assertLess(abs(b["residual"][unit]), 1e-10 * scale)
                recomputed = b["final"][unit] - b["initial"][unit] - b["wall"][unit]
                self.assertAlmostEqual(recomputed / b["boundary"][unit], 1., places=7)
            for p0, result in zip(study.PRESSURES, case["results"], strict=True):
                self.assertEqual(result["initial_pa"], p0)
                self.assertEqual(sum(result["counts"].values()), 55)
                if case["cells"] != study.GRIDS[-1]:
                    continue
                rows = []
                for drop, level, ref in zip(study.DROPS, result["levels"],
                                           data["observations"]["PT201"]["levels"], strict=True):
                    self.assertEqual(drop, level["drop_bar"])
                    for name, delay in zip(report["targets"], level["delays_us"], strict=True):
                        target = data["observations"][name]["levels"][study.DROPS.index(drop)]
                        rows.append(study.compare(ref, target, delay if delay is not None else np.inf,
                                                  data["source"]["window_us"][1]))
                for key, value in study.summary(rows).items():
                    if key.endswith("_us"):
                        self.assertAlmostEqual(value, result[key], delta=.001)
                    else:
                        self.assertEqual(value, result[key])


if __name__ == "__main__":
    unittest.main()
