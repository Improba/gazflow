"""Independent checks for the enclosure, using Python's standard library."""
from decimal import Decimal, localcontext
from fractions import Fraction as F
import hashlib
import json
from pathlib import Path
import unittest

from contact import (CASES, P, ROOT_PI, S, crossing, divide, losses, profile,
                     run, source)

HERE = Path(__file__).resolve().parent


class Enclosure(unittest.TestCase):
    def test_protocol(self):
        digest = hashlib.sha256((HERE / "criteres.md").read_bytes()).hexdigest()
        self.assertEqual(digest, "237aafad210d36fa2b777042af327bfa42881a0de6c916514df8972e7a974a86")

    def test_machin(self):
        # Alternating partial sums bound arctan(1/n).
        def arctan(n):
            terms = [F((-1)**i, (2*i+1) * n**(2*i+1)) for i in range(13)]
            return sum(terms[:-1]), sum(terms)
        a, b = arctan(5), arctan(239)
        self.assertLess(F(ROOT_PI[0], S)**2, 16*a[0] - 4*b[1])
        self.assertGreater(F(ROOT_PI[1], S)**2, 16*a[1] - 4*b[0])

    def test_darcy_and_profile_scale(self):
        # Reconstruct the coefficients from the historical SI equations.
        c, area = 400, F(1, 4)
        impedance = c / area
        self.assertEqual(P, 4_500_000 * S / impedance)
        for name, darcy in (("A", F(".020")), ("B", F(".030"))):
            coefficient = CASES[name][1]  # K / sqrt(pi)
            self.assertEqual(darcy * c**2 / (2 * area * impedance), coefficient)
            # d(P0²)/d(v-u), after dividing out sqrt(pi).
            self.assertEqual(darcy * c**2 * 9 * c / (2 * area**2 * impedance**2),
                             9 * coefficient)

    def test_continuation(self):
        # Bound exp(3/2) by four terms and a geometric tail of ratio 3/10.
        z = F(3, 2)
        self.assertLess(1 + z + z**2/2 + z**3/6 + z**4/(24*(1-z/5)), 5)
        self.assertLess(4 * F("5.1") * (1 - F(1, 5)), 17)
        self.assertLess(12 * F(".018") + F(17, 2), 9)
        self.assertGreater(-12 * F(".1"), -2)
        self.assertGreater(F(P, S) - 5, 2800)
        # exp(-1/2) >= 1/2, sufficient after an immediate cutback.
        self.assertGreater((11 + F(".44"))/2 - F(".44"), F("2.4"))

    def test_derivative_bounds(self):
        # Check the arithmetic in preuve.md using rational upper bounds.
        c = F("5.4")  # K/2
        p = F(2800)
        self.assertLess(6 * F(ROOT_PI[1], S), 2*c)
        self.assertLess(P**2 + 9 * 2*c * 6 * S**2, (2820*S)**2)
        q = F("7.56")
        self.assertLess(3 + (F(".11") + 9)/2, q)
        self.assertLess(c * (q**2/p - F(9, 2820)), F(".1"))
        self.assertLess(c * 9/p, F(".018"))
        self.assertLess(6*F(".018"), F(".11"))
        self.assertLess((c * 9)**2/p**3, F(".000001"))
        self.assertLess(c * (8/p + 73/p**2), F(".016"))
        self.assertLess(c * (F(".5")/p + 16/p**2 + 146/p**3), F(".002"))
        lu, lv = F(".1") + 3 + F(".02"), F(".1") + F(".04")
        gu, gv = F(".05"), F(".0025")
        self.assertLess(F(".016")*lu, gu)
        self.assertLess(F(".016")*lv, gv)
        self.assertLess(6*gv, F(".02"))
        self.assertLess(F(".02") + F("5.1")/2 + 6*gu, 3)
        self.assertLess(F(".1") + F(".02") + F("5.1")/4, F("1.4"))
        self.assertLess(F(".002")*lv**2 + F(".016")*(F(".002") + gv + F("1e-6")), F(".0002"))
        self.assertLess(6 * F(".0002"), F(".002"))
        self.assertLess(F(".002")*lu**2 + F(".016")*(1 + gu + F("1e-6")), F(".04"))
        self.assertLess(gv + F(".002") + F("1.4")/2 + gu + 6*F(".04"), 1)
        self.assertLess(gu + 2*gv + F(".002") + F("1.4")/4, F(".5"))

    def test_source_rounding(self):
        self.assertEqual(divide((-4, -2), 3), (-2, 0))
        for coefficient in (4, 6):
            k = tuple(z * coefficient for z in ROOT_PI)
            for offset in (0, 1, 237):
                p0 = profile(k, offset, 40)
                self.assertLessEqual(p0[0]**2, P*P + F(9*k[0]*S*offset, 40))
                self.assertGreaterEqual(p0[1]**2, P*P + F(9*k[1]*S*offset, 40))
                for r, left in [(-S+1, -S+3), (0, 0), (S-7, 9*S-1)]:
                    a, b = source((r, r+1), (left, left+1), p0, k)
                    for z in k:
                        for p in p0:
                            for x in (r, r+1):
                                for w in (left, left+1):
                                    q = 3*S + F(x+w, 2)
                                    g = z * (F(9*S, p) - q*q / (S * (p + F(x-w, 2)))) / 2
                                    self.assertLessEqual(a, g)
                                    self.assertGreaterEqual(b, g)

    def test_no_friction(self):
        with localcontext() as ctx:
            ctx.prec = 48
            for d, *_ in CASES.values():
                for hz in (20, 40):
                    y = losses(d, 0, hz)
                    for i, (a, b) in enumerate(y):
                        exact = 4*d * (1 - (-Decimal(i)/(4*hz)).exp())
                        self.assertLessEqual(a, exact)
                        self.assertLessEqual(exact, b)
                    for level in (5, 12):
                        root = -4 * (1 - Decimal(S*level)/(4*d)).ln()
                        a, b = crossing(y, level, hz)
                        self.assertLessEqual(a, F(root))
                        self.assertLessEqual(F(root), b)

    def test_published(self):
        report = json.loads((HERE / "resultats.json").read_text())
        self.assertEqual({name: run(name) for name in CASES}, report)
        for data in report.values():
            for field in ("moc_delay_us", "b07_delay_us", "last_served_delay_us"):
                for lo, hi in data[field]:
                    self.assertTrue(0 < lo < hi)
            self.assertGreater(data["second_wave_earliest_us"][0], 16_000_000)

    def test_refuses_unqualified_data(self):
        for args in [(3*S, 4, 20), (4*S, 7, 40), (4*S, 4, 10)]:
            with self.assertRaises(ValueError):
                losses(*args)


if __name__ == "__main__":
    unittest.main()
