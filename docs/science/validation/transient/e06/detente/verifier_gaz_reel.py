"""Contrôle croisé en densité, sans quadrature en pression."""

import json
import math
import unittest

import gaz_reel as m
from gaz_reel import cp


class Tests(unittest.TestCase):
    def test_bounds(self):
        for args in [(0, 1, 1), (1, 0, 4), (1, 1, 4), (1, 2, 0)]:
            with self.assertRaises(ValueError):
                m.simpson(math.exp, *args)
        with self.assertRaises(ValueError):
            m.read("reference.json", "0" * 64)

    def test_integral(self):
        self.assertAlmostEqual(m.simpson(lambda x: x**3, 1, 3, 6), 20)
        state = lambda p: (1.0, 1.0)
        with self.assertRaises(ValueError):
            m.sonic(state, 100, 16)

    def test_density(self):
        result = json.loads((m.HERE / "gaz_reel.json").read_text())["results"]
        self.assertEqual(len(result), 6)
        for series in result:
            if series["law"] == "ideal":
                continue
            p0 = series["initial_pa"]
            gas = cp.AbstractState(series["law"], "Nitrogen")
            gas.update(cp.PT_INPUTS, p0, 283.15)
            s0, r0 = gas.smass(), gas.rhomass()

            def state(rho):
                # Sélectionner la température par inversion explicite de s(rho,T).
                a, b = 160.0, 300.0
                for _ in range(38):
                    t = (a + b) / 2
                    gas.update(cp.DmassT_INPUTS, rho, t)
                    if gas.smass() < s0:
                        a = t
                    else:
                        b = t
                self.assertAlmostEqual(gas.smass(), s0, 5)
                return gas.p(), gas.speed_sound()

            for row in series["rows"] + [
                dict(drop_bar=(p0 - series["critical_pa"]) / 1e5, speed_m_s=0.0)
            ]:
                a, b = r0 * 0.34, r0
                for _ in range(38):
                    r = (a + b) / 2
                    if state(r)[0] < p0 - 1e5 * row["drop_bar"]:
                        a = r
                    else:
                        b = r
                p, c = state(r)
                self.assertLess(abs(p - p0 + 1e5 * row["drop_bar"]), 0.001)
                # Gauss-Legendre à deux points, 24 panneaux. dp = c² drho.
                h = (r0 - r) / 24
                grid = [
                    r + h * (i + 0.5 + sign / math.sqrt(12))
                    for i in range(24)
                    for sign in (-1, 1)
                ]
                v = c - h / 2 * math.fsum(state(q)[1] / q for q in grid)
                self.assertLess(abs(v - row["speed_m_s"]), 1e-4)


if __name__ == "__main__":
    unittest.main()
