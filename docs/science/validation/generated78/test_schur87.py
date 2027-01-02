from copy import deepcopy
from math import pi
import unittest

from schur87 import Boxes, gaps


def pipe(load, scale=1, cells=1):
    return dict(network=dict(nodes=[dict(id="in"), dict(id="out")],
                             edges=[{"from": "in", "to": "out", "id": "p",
                                     "length_m": cells*25*scale, "diameter_m": 0.6*scale}]),
                conditions=[dict(time_s=i*scale/8, pressure_pa_abs={"in": 3e6},
                                 mass_injection_kg_s={"out": v})
                            for i, v in enumerate([0., load, 0., -load])])


class TestReduction(unittest.TestCase):
    def test_signed_step(self):
        for r in [-1.25, 0., 1.25]:
            op = Boxes(pipe(-r))
            x, [(q, actual)] = op.stage(0.125, ([0., 0.], [(0., 0.)]), True)
            theta = op.theta
            admittance = pi * 0.6**2 / 1600
            self.assertAlmostEqual(actual, r, places=12)
            self.assertAlmostEqual(x[1], -2*r/(admittance*(theta+1/theta)), places=9)
            self.assertAlmostEqual(q, r*(1-theta**2)/(1+theta**2), places=11)

    def test_similarity(self):
        ref = list(Boxes(pipe(2., cells=5)).trace())
        transformed = list(Boxes(pipe(-12., scale=2, cells=5), dx=50., dt=.25).trace())
        rest = ref[0][3]
        for (t, p, f, m), (s, r, g, n) in zip(ref, transformed, strict=True):
            self.assertEqual(s, 2*t)
            self.assertAlmostEqual(r["out"] - 3e6, -1.5*(p["out"]-3e6), places=7)
            for a, b in zip(f["p"], g["p"], strict=True):
                self.assertAlmostEqual(b, -6*a, places=9)
            self.assertAlmostEqual(n - 8*rest, -12*(m-rest), places=8)

    def test_missing_and_invalid_records(self):
        ref = list(Boxes(pipe(1.)).trace())
        trial = deepcopy(ref)
        trial[1][2]["p"][1] += 1e-6
        self.assertEqual(gaps(ref, trial)["failed"], ["flow_kg_s"])
        trial[1][1]["out"] = float("nan")
        for bad in (trial, ref[:-1]):
            with self.assertRaises(ValueError):
                gaps(ref, bad)
        with self.assertRaises(ValueError):
            Boxes(pipe(1.), dt=0.0625)
