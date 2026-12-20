"""Contrôle du premier pas et des moyennes de cellule en gaz parfait."""
import unittest

import numpy as np

import amorce
from amorce import eu, lois
import initial as ref


class Reference(unittest.TestCase):
    def test_exact_conservative_mean_equals_euler_predictor(self):
        _, out = ref.outlet(ref.REST)
        for lam in (.225, .1125, .05625):
            for value, rest, left, right in zip(ref.average(0., 1 / lam), ref.REST,
                                                out, (0., 1., 0.), strict=True):
                self.assertAlmostEqual(value, rest + lam * (left - right), places=13)

    def test_relative_errors_in_table(self):
        for lam, expected in ((.225, (-1.2400, -1.1186)),
                              (.1125, (-.6517, -.6185)), (.05625, (-.3333, -.3246))):
            a, b, _ = ref.first_step(lam)
            result = tuple(round(100 * (p / ref.STAR - 1), 4) for p in (a, b))
            self.assertEqual(result, expected)


class Integration(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.exe = cls.enterClassContext(amorce.executable())
        cls.tab = lois.table("ideal", lois.FINE)
        cls.rest = lois.initial("ideal", eu.P0)
        cls.scale = np.array([eu.P0 / eu.C0**2, eu.P0 / eu.C0, eu.P0])

    def test_all_conserved_fields_in_an_ideal_fan(self):
        # A face on the head, or the head strictly inside a cell.
        for rays in ([0., .05, .2, .5, .95, 1., 1.1, 2.], [0., .04, .47, .83, 1.08, 3.]):
            expected = [ref.average(a, b) for a, b in zip(rays[:-1], rays[1:], strict=True)]
            for time in (.0003, .003):
                cells = amorce.project(self.exe, self.tab, self.rest, eu.C0 * time * np.array(rays), time)
                np.testing.assert_allclose(cells / self.scale, expected, rtol=0., atol=2e-7)

    def test_pressure_at_euler_stage_and_first_accepted_state(self):
        for n in (32, 128, 512):
            dx = eu.L * (.25 / n + .75 / n**2)
            transit = dx / eu.C0
            times, _, _, stages, profiles = amorce.solve(
                self.exe, self.tab, self.rest, [2.], n, 0., 3.1 * transit,
                widths=0, snapshots=(.1 * transit,))
            self.assertEqual(profiles[0][0], times[1])
            a, b, expected = ref.first_step(times[1] / transit)
            np.testing.assert_allclose(profiles[0][1][0] / self.scale, expected, rtol=0., atol=2e-7)
            np.testing.assert_allclose(stages[[0, 0, 1], [0, 1, 0]] / eu.P0,
                                       [ref.STAR, a, b], rtol=0., atol=2e-7)
