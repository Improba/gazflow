"""Contrôles analytiques de la reconstruction du retour d'onde."""

import unittest
from retour import fixed_time, position, time, wall


class Hodograph(unittest.TestCase):
    def test_edges(self):
        for r in (0., .05, .1, 1/6):
            self.assertAlmostEqual(time(r, 0), (1-r)**-3)
            self.assertAlmostEqual(position(r, 0), (1-6*r)*time(r, 0))
            self.assertAlmostEqual(position(r, r), 1.)
            self.assertAlmostEqual(wall(time(r, r)), r)

    def test_characteristics(self):
        h = 1e-6
        for r, s in ((.1, .05), (.15, .12), (.12, .12)):
            for dr, ds, speed in [(h, 0., -1-4*r+6*s), (0., h, 1-6*r+4*s)]:
                dx = position(r+dr, s+ds) - position(r-dr, s-ds)
                dt = time(r+dr, s+ds) - time(r-dr, s-ds)
                self.assertAlmostEqual(dx/dt, speed, places=8)

    def test_refuse_extrapolation(self):
        for invalid in (1., 5.):
            with self.assertRaises(ValueError):
                fixed_time(invalid)
        with self.assertRaises(ValueError):
            fixed_time(2.5)(0.)
        self.assertAlmostEqual(fixed_time(2.5)(.999999), (1-2*wall(2.5))**7, places=9)


if __name__ == "__main__":
    unittest.main()
