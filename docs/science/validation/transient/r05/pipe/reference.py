"""Analytic continuity, inertia and boundary-mode witness independent of the Rust integration."""
import math
import unittest

C = math.sqrt(150000.0)
H = 1500.0
S = .05
L = 10000.
V = 1000.


def root():
    lo, hi = math.pi/2, math.pi
    for _ in range(60):
        z = (lo + hi)/2
        if math.sin(z) + (V/(S*L))*z*math.cos(z) > 0:
            lo = z
        else:
            hi = z
    return (lo + hi)/2


Z = root()
OMEGA = C * Z / L


def exact(t, u, case):
    if case == "balanced":
        return 2.7e6, 5., 18000., 9000.
    if case not in ("depletion", "wave"):
        raise ValueError("Invalid reference case")
    amp = H if case == "wave" else 0
    psi = amp * math.sin(OMEGA*t)
    p = 2.7e6 - 300*t + psi*math.cos(Z*(1-u))
    q = 4+u + S*amp/C*math.sin(Z*(1-u))*math.cos(OMEGA*t)
    tank = V*(2.7e6 - 300*t + psi*math.cos(Z))/150000
    pipe = S*L*(2.7e6 - 300*t + psi*math.sin(Z)/Z)/150000
    return p, q, tank, pipe


def total_error(tank, pipe, injected, delivered):
    return tank + pipe - 27000 - injected + delivered


class Witness(unittest.TestCase):
    def test_constant_and_wrong_interface(self):
        self.assertEqual(exact(3600, 0, "depletion"), (1620000., 4., 10800., 5400.))
        self.assertEqual(exact(5400, 1, "depletion"), (1080000., 5., 7200., 3600.))
        self.assertEqual(total_error(7200, 3600, 10800, 27000), 0.)
        self.assertEqual(total_error(7200, 5400, 7200, 18000), -3600.)
        self.assertEqual(exact(5400, 1, "balanced"), (2700000., 5., 18000., 9000.))

    def test_wave_boundary_and_independent_volume_integral(self):
        self.assertAlmostEqual(Z, 1.8365972031521256, places=14)
        for t in (0., 8., 16.):
            p, q, tank, pipe = exact(t, 0., "wave")
            self.assertAlmostEqual(tank, p / 150., places=10)
            self.assertAlmostEqual(total_error(tank, pipe, 2*t, 5*t), 0., places=9)
            rate = (V/150000)*(-300+H*OMEGA*math.cos(Z)*math.cos(OMEGA*t))
            self.assertAlmostEqual(rate, 2-q, places=12)
            self.assertEqual(exact(t, 1., "wave")[1], 5.)
        p, q, tank, pipe = exact(16., 0., "wave")
        self.assertAlmostEqual(p, 2694842.291025, delta=1e-6)
        self.assertAlmostEqual(q, 4.078349814, delta=1e-9)
        self.assertAlmostEqual(tank, 17965.615273, delta=1e-6)
        self.assertAlmostEqual(pipe, 8986.384727, delta=1e-6)
        self.assertAlmostEqual(exact(16., 1., "wave")[0], 2696561.756169, delta=1e-6)


if __name__ == "__main__":
    unittest.main()
