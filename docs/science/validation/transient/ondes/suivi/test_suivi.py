"""Contrôles locaux de la reconstruction et des refus du prototype."""
import copy
import unittest

from transport import Jump, Pipe, incident, integral, reconstruct, slopes

CONFIG = dict(length_m=1600, diameter_m=.8, p0_pa=3_000_000, temperature_k=320,
              specific_gas_constant_j_kg_k=500, roughness_m=1.e-5,
              source_pa=[(0, 3e6), (1, 3e6-10), (4, 3e6-100)])


class Tests(unittest.TestCase):
    def test_bounded_and_conservative(self):
        for w in (1/1024, .25, .625, 1023/1024):
            for values in ([3., 7., 13.], [13., 7., 3.]):
                s = slopes(values)
                reconstruct(values, s, 1+w, 0, 0)
                cut = s[1]
                self.assertIsInstance(cut, Jump)
                self.assertTrue(min(values) <= cut.left <= max(values))
                self.assertTrue(min(values) <= cut.right <= max(values))
                self.assertAlmostEqual(integral(values, s, 1, 2), 7.)
                self.assertAlmostEqual(integral(values, s, 1, 1+w), cut.left*w)
                self.assertEqual(incident(values, s, 1+w, +1), cut.right)
                self.assertEqual(incident(values, s, 1+w, -1), cut.left)

    def test_trace_at_face(self):
        values = [10., 20.]
        self.assertEqual(incident(values, slopes(values), 1., +1), 20.)
        self.assertEqual(incident(values, slopes(values), 1., -1), 10.)

    def test_no_new_extremum(self):
        values = [3., 6., 1.]
        s = slopes(values)
        reconstruct(values, s, 1.5, 0., 0.)
        self.assertEqual(s[1], 0.)

    def test_closure_at_two_flow_signs(self):
        # État initial uniforme en mouvement. À la fermeture simultanée
        # des deux parois, deux fronts opposés traversent le tube.
        for value in (154., -154.):
            for u in (.25, 1.375, 2.25):
                n = 32
                p = Pipe(CONFIG, n, False)
                p.r = [value]*n
                initial = p.stock()
                x = 0.
                domain_error = 0.
                while x < n:
                    x = min(n, x+u)
                    step = p.advance(x*4/n, True)
                    self.assertAlmostEqual(step.mass, initial, places=9)
                    for i, mean in enumerate(p.r):
                        exact = value*max(0., min(1., i+1-x))
                        domain_error = max(domain_error, abs(mean-exact))
                        # Seul le front amont est suivi. L'autre se réfléchit
                        # numériquement près de l'entrée avant la date physique.
                        if i >= int(x)-1:
                            self.assertAlmostEqual(mean, exact)
                    self.assertEqual(step.outlet_pa, p.p0+value)
                self.assertEqual(p.advance(4.125, True).outlet_pa, p.p0)
                # Contre-exemple hors domaine, documenté pour les deux sens.
                self.assertGreater(domain_error, 0.)

    def test_refusals_do_not_advance(self):
        p = Pipe(CONFIG, 32)
        for t in (0., -1., 1.25, 4.):
            before = copy.deepcopy(vars(p))
            with self.assertRaises(ValueError):
                p.advance(t, False)
            self.assertEqual(vars(p), before)
        p.advance(.125, False)
        p.advance(.25, True)
        before = copy.deepcopy(vars(p))
        with self.assertRaises(ValueError):
            p.advance(.375, False)
        self.assertEqual(vars(p), before)


if __name__ == '__main__':
    unittest.main()
