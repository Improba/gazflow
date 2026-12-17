"""Contrôles analytiques sur une carte jouet indépendante des coefficients du 135."""
import unittest
from fractions import Fraction as F
from power135 import minimum_qh, shaft_bound, check_axis, input_power


class TestEnvelope(unittest.TestCase):
    # H = n + (-1 + 0.1 n) Q², n ≥ 2. Bords S=4 Q, C=Q.
    h = (0, 1, 0, 0, 0, 0, -1, F(1,10), 0)
    surge = (0, 4, 0)
    choke = (0, 1, 0)

    def test_cover(self):
        # Sur [1/4, 1] la borne est 39/80. Au-delà, Q C(Q) ≥ 1.
        bound = minimum_qh(self.h, self.surge, self.choke, 2, F(1,4), 1)
        self.assertEqual(bound, F(39,80))
        self.assertEqual(shaft_bound(bound, 2), 975)
        self.assertEqual(input_power((F(1,100),0,0)), 10)

    def test_unjustified_extrapolation(self):
        for h, s, c in ((self.h, (5,4,0), self.choke),
                        (self.h, self.surge, (0,-1,0)),
                        (self.h[:7]+(-1,0), self.surge, self.choke)):
            with self.assertRaises(ValueError):
                minimum_qh(h,s,c,2,F(1,4),1)
        with self.assertRaises(ValueError):
            input_power((0, F(1,100), 0))

    def test_speed_instead_of_flow(self):
        check_axis((0,2,0), [(3,3000,6)])
        for point in [(3,3000,6000),(3,3,6)]:
            with self.assertRaises(ValueError):
                check_axis((0,2,0), [point])


if __name__ == "__main__":
    unittest.main()
