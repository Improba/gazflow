"""Contrôles de la méthode de comparaison, indépendants du verdict expérimental."""
import unittest
from experiment import CONFIG, DATES, PHASES, exact, primitive, restrict, source_only, wave
from transport import Pipe, slopes, integral


class Tests(unittest.TestCase):
    def test_return_and_left_trace(self):
        for a, f in PHASES.values():
            self.assertEqual(wave(a+1, a, f), -500)
            self.assertEqual(wave(f, a, f), -1000)
            self.assertEqual(wave(f+1/128, a, f), 0)
            self.assertEqual(wave(a+9, a, f), -500)
            self.assertEqual(primitive(16, a, f), -2000*(f-a-1))

    def test_exact_projection_and_inventory(self):
        for a, f in PHASES.values():
            for t in DATES:
                coarse = exact(t, 32, a, f)
                fine = restrict(exact(t, 64, a, f))
                for (p, q), (p2, q2) in zip(coarse, fine, strict=True):
                    self.assertAlmostEqual(p, p2)
                    self.assertAlmostEqual(q, q2)
                mean_pressure = sum(p for p, q in coarse)/32
                self.assertAlmostEqual(mean_pressure, -1000*(f-a-1)/8)

    def test_fractional_foot(self):
        v = [3+2*(i+.5) for i in range(10)]
        self.assertAlmostEqual(integral(v, slopes(v), 1.25, 4.75),
                               3*(4.75-1.25)+4.75**2-1.25**2)

    def test_closed_pulse(self):
        pipe = Pipe(dict(CONFIG, source_pa=[]), 64, False)
        pipe.r[3:12] = [400.]*9
        initial = pipe.stock()
        for _ in range(84):
            step = pipe.advance(pipe.t+1.5*pipe.dx/pipe.c, True)
            self.assertAlmostEqual(step.mass, initial, places=9)
            self.assertEqual(step.inlet_kg, 0)
            self.assertEqual(step.outlet_kg, 0)
            self.assertLessEqual(max(pipe.r+pipe.l), 400.+1.e-10)
            self.assertGreaterEqual(min(pipe.r+pipe.l), -1.e-10)
        self.assertGreater(max(pipe.r), 100.)

    def test_ramp_then_close(self):
        pipe = Pipe(dict(CONFIG, source_pa=[(0, 3e6), (1, 3e6-100)]), 64, False)
        initial = pipe.stock()
        for k in range(1, 9):
            step = pipe.advance(k/8, False)
        self.assertAlmostEqual(step.mass-initial, -50/pipe.z, places=9)
        self.assertAlmostEqual(step.flow, -100/pipe.z)
        self.assertEqual(pipe.advance(1.125, True).flow, 0.)

    def test_source(self):
        for sign in (-1., 1.):
            self.assertTrue(all(not row['failures'] for row in source_only(sign)))


if __name__ == '__main__':
    unittest.main()
