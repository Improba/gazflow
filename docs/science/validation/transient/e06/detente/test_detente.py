"""Contrôles de la solution de similitude et du traitement des observables."""

from dataclasses import replace
from itertools import product
import json
from math import fsum, isclose, nextafter, inf
import os
from pathlib import Path
import unittest

from detente import nitrogen, reference
from essai11 import arrival, compare, fit, passage


def simpson(f, a, b, count=512):
    h = (b-a) / count
    samples = fsum((2 if i % 2 == 0 else 4) * f(a + h*i) for i in range(1, count))
    return h * (f(a) + samples + f(b)) / 3


class Ideal(unittest.TestCase):
    def test_sonic_limit_and_pressure_plateau(self):
        fan = nitrogen()
        # Pour γ = 7/5, c*/c₀ = 5/6 et p*/p₀ = (5/6)^7.
        self.assertAlmostEqual(fan.critical_pa / fan.pressure_pa, 78125/279936, places=14)
        for back in [fan.critical_pa, .9*fan.critical_pa, .1*fan.critical_pa]:
            gas = replace(fan, back_pa=back)
            self.assertTrue(gas.choked)
            s = gas.state(0, .001)
            self.assertEqual(s.outward_m_s, s.sound_m_s)
            self.assertAlmostEqual(s.outward_m_s / gas.c0, 5/6)
            self.assertAlmostEqual(s.temperature_k / gas.temperature_k, 25/36)
            self.assertEqual(gas.first(0, gas.critical_pa), 0.)
            self.assertIsNone(gas.first(.01, gas.critical_pa))
        sub = replace(fan, back_pa=fan.pressure_pa * (11/12)**7)
        self.assertFalse(sub.choked)
        self.assertAlmostEqual(sub.tail_m_s / fan.c0, .5)
        t = sub.horizon / 2
        self.assertEqual(sub.state(0., t), sub.state(.24*sub.length_m, t))
        self.assertAlmostEqual(sub.first(.25*sub.length_m, sub.back_pa), t)
        self.assertIsNone(sub.first(.25*sub.length_m, sub.back_pa - 1))

    def test_pressure_integral_and_first_passage(self):
        # Munkejord et al., équation (3), quadrature indépendante dans l'espace des pressions.
        gas = nitrogen()
        def integrand(p):
            rho = gas.rho0 * (p/gas.pressure_pa)**(1/gas.gamma)
            return 1/(gas.gamma*p*rho)**.5
        for drop in (2, 5, 10, 15, 20):
            p = gas.pressure_pa - 1e5*drop
            u = simpson(integrand, p, gas.pressure_pa)
            rho = gas.rho0 * (p/gas.pressure_pa)**(1/gas.gamma)
            c = (gas.gamma*p/rho)**.5
            t = gas.first(.799, p)
            self.assertTrue(isclose(.799/t, c-u, rel_tol=1e-12))
            self.assertTrue(isclose(gas.state(.799, t).pressure_pa, p, rel_tol=1e-13))
            self.assertGreater(gas.state(.799, t*.999).pressure_pa, p)

    def test_balances_against_spatial_quadrature(self):
        for gamma, back in product((1.1, 1.31, 1.4, 5/3), (1e5, 4e6)):
            gas = replace(nitrogen(), gamma=gamma, back_pa=back)
            t = .73*gas.horizon
            row = gas.balance(t)
            scales = gas.balance(0.)
            # Simpson par région sur l'état ponctuel, sans primitive spatiale.
            limits = (0., gas.tail_m_s*t, gas.c0*t, gas.length_m)
            def integrate(f):
                return gas.area * fsum(simpson(lambda x: f(gas.state(x, t)), a, b)
                                       for a, b in zip(limits, limits[1:]) if b > a)
            for key, f in [
                ("mass_kg", lambda s: s.density_kg_m3),
                ("outward_momentum_kg_m_s", lambda s: s.density_kg_m3*s.outward_m_s),
                ("internal_j", lambda s: s.density_kg_m3*gas.r_j_kg_k*s.temperature_k/(gamma-1)),
                ("kinetic_j", lambda s: s.density_kg_m3*s.outward_m_s**2/2),
            ]:
                self.assertTrue(isclose(integrate(f), row[key], rel_tol=2e-10), key)
            for key, scale in (("residual_kg", scales["mass_kg"]),
                               ("residual_j", scales["energy_j"]),
                               ("residual_kg_m_s", scales["mass_kg"]*gas.c0)):
                self.assertLess(abs(row[key]), 1e-12*scale)
            self.assertLess(gas.balance(gas.horizon)["mass_kg"], row["mass_kg"])

    def test_horizon_and_domain(self):
        gas = nitrogen()
        self.assertEqual(gas.state(0, 0), gas.state(gas.length_m, gas.horizon))
        self.assertEqual(gas.first(1., gas.pressure_pa), 0.)
        for x in (.1, 5, 60):
            last = gas.state(x, gas.horizon).pressure_pa
            self.assertEqual(gas.first(x, last), gas.horizon)
            self.assertIsNone(gas.first(x, nextafter(last, 0)))
        for kwargs in ({"gamma": 1.}, {"back_pa": gas.pressure_pa}, {"length_m": -1},
                       {"temperature_k": 0.}, {"pressure_pa": float("nan")}, {"diameter_m": inf}):
            with self.assertRaises(ValueError):
                replace(gas, **kwargs)
        for t in [-.1, nextafter(gas.horizon, inf)]:
            with self.assertRaises(ValueError):
                gas.state(.01, t)
            with self.assertRaises(ValueError):
                gas.balance(t)
        with self.assertRaises(ValueError):
            gas.first(gas.length_m+1., gas.pressure_pa)
        with self.assertRaises(ValueError):
            gas.first(.01, -1)

    def test_weak_expansion_kinetic_energy(self):
        gas = replace(nitrogen(), back_pa=5.13e6-1)
        self.assertGreater(gas.balance(gas.horizon)["kinetic_j"], 0.)


class Data(unittest.TestCase):
    def test_first_interval_and_offsets(self):
        times = [-45000, -5000, 0, 10, 20, 30, 40]
        p = [51, 51, 51, 47, 51, 49, 45]
        a = arrival(times, p, 2)
        self.assertEqual(a["interpolated_us"], 5)
        self.assertEqual(a["returns"], 1)
        self.assertEqual(arrival(times, [v+1 for v in p], 2)["interpolated_us"], 5)
        self.assertIsNone(passage([1, 2, 3], [0, 1, 2], 3))
        with self.assertRaises(ValueError):
            passage([1, 1], [0, 3], 2)

    def test_fit_and_bounds_by_corner_enumeration(self):
        xs = [.08, .18, .28, .484, .799]
        times = [90+4000*x for x in xs]
        rows = [dict(interpolated_us=t, sensitivity_us=[t-10, t+10]) for t in times]
        result = fit(xs, rows)
        self.assertAlmostEqual(result["speed_m_s"], 250.)
        speeds = []
        for tt in product(*(a["sensitivity_us"] for a in rows)):
            slopes = [(xs[i]-xs[j], tt[i]-tt[j]) for i in range(5) for j in range(i)]
            speeds.append(1e6*fsum(dx*dx for dx, _ in slopes)/fsum(dx*dt for dx, dt in slopes))
        for got, expected in zip(result["sensitivity_m_s"], [min(speeds), max(speeds)]):
            self.assertAlmostEqual(got, expected, places=10)
        self.assertEqual(fit(xs, rows[::-1])["status"], "unordered_crossings")
        self.assertEqual(fit(xs, rows[:4]+[None])["status"], "missing_crossing")

    def test_published_reference(self):
        saved = json.loads(Path(__file__).with_name("reference.json").read_text())
        self.assertEqual(saved, reference())

    @unittest.skipUnless(os.environ.get("AZOTE_XLSX"), "classeur externe non fourni")
    def test_sealed_observations(self):
        saved = json.loads(Path(__file__).with_name("confrontation.json").read_text())
        self.assertEqual(saved, compare(Path(os.environ["AZOTE_XLSX"])))


if __name__ == "__main__":
    unittest.main()
