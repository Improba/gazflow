"""Contrôles du changement de repère, des moyennes, des étages et des refus."""

import unittest

import numpy as np

import amorce as a
from amorce import eu, lois


class Amorce(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.exe = cls.enterClassContext(a.executable())
        cls.cases = [(lois.table(law, lois.FINE), lois.initial(law, eu.P0))
                     for law in ("ideal", "PR", "HEOS")]

    def test_historiques(self):
        for tab, rest in self.cases:
            for factor in (0., .010):
                args = self.exe, tab, rest, [.08, 20.], 512, factor, .005
                t, p, b = a.etude.solve(*args)
                tt, pp, bb, stages = a.solve(*args, widths=0)
                np.testing.assert_array_equal(tt, t)
                np.testing.assert_array_equal(pp, p)
                self.assertEqual({k: bb[k] for k in b}, b)
                self.assertEqual(bb["start_step"], 0)
                self.assertEqual(stages.shape, (len(t)-1, 2))
                self.assertEqual(stages.min(), b["min_exit_pa"])
                self.assertLess(stages[0, 1], stages[0, 0])

    def test_bilan_amorce(self):
        time = .002
        # Une cellule recoupe la tête et la dernière reste entièrement au repos.
        edges = np.array([0., .015, .35, .9, 1.])
        for tab, (r, e) in self.cases:
            u = a.project(self.exe, tab, (r, e), edges, time)
            initial = np.array([r, 0., r*e])
            np.testing.assert_array_equal(u[-1], initial)
            z, v, h, p = lois.call(self.exe, "sonic", tab, lois.raw(r, 0, e))
            p0 = lois.evaluate(self.exe, tab, [(r, e)])[0, 0]
            net = np.array([z*v, z*v*v + p-p0, v*(z*(h+.5*v*v)+p)])
            np.testing.assert_allclose(np.diff(edges) @ (u-initial), time*net, rtol=2e-14)
            # Une seule cellule englobe cette fois tout l'éventail.
            full = a.project(self.exe, tab, (r, e), [0., 1.], time)
            np.testing.assert_allclose(full[0], initial + time*net, rtol=2e-14)

    def test_relais_et_profils(self):
        n = 512
        x = np.arange(n+1)/n
        edges = eu.L * (x/4 + .75*x*x)
        for tab, rest in self.cases:
            args = self.exe, tab, rest, [.08, 20.], n, 0., .005
            t, p, b, stages, profiles = a.solve(*args, snapshots=(.001, .005))
            k = b["start_step"]
            speed = lois.evaluate(self.exe, tab, [rest])[0, 1]
            self.assertTrue(t[k-1]*speed < 32*edges[1] <= t[k]*speed)
            self.assertTrue(np.all(stages[:k] == stages[0, 0]))
            self.assertTrue(np.any(stages[k:] != stages[0, 0]))
            self.assertLess(np.min(stages[k:]), stages[0, 0])
            self.assertEqual(len(p), len(t))
            (time, u), (end, final) = profiles
            self.assertTrue(.001 <= time < .001+t[1])
            self.assertEqual(end, .005)
            np.testing.assert_array_equal(u, a.project(self.exe, tab, rest, edges, time))
            np.testing.assert_allclose(eu.AREA * (np.diff(edges) @ final),
                                       list(b["final"].values()), rtol=1e-13)
            r, m, energy = final[0]
            out = lois.call(self.exe, "sonic", tab,
                            lois.raw(r, m/r, energy/r-.5*(m/r)**2))
            self.assertAlmostEqual(b["final_exit_pa"], out[-1], delta=1e-6)

    def test_refus(self):
        tab, rest = self.cases[-1]
        args = self.exe, tab, rest, [.08], 512
        for reason, factor, end in (("frottement", .010, .005), ("relais", 0., .001),
                                    ("réflexion", 0., .2)):
            with self.assertRaisesRegex(ValueError, reason):
                a.solve(*args, factor, end)
        with self.assertRaisesRegex(ValueError, "instants"):
            a.solve(*args, 0., .005, snapshots=(.004, .003))
        for edges in ([.1, 1.], [0., .2, .2, 1.], [0., .1]):
            with self.assertRaises(ValueError):
                a.project(self.exe, tab, rest, edges, .002)


if __name__ == "__main__":
    unittest.main()
