"""Synthetic states only. No dependency on the observed trajectory."""
from math import sqrt
import unittest

import estimate as e
import propagate as p


def packet(i, q=500.):
    return {"time_s":(i+1)*e.DT,"readings":{
        k:sqrt(8.4e6**2 - e.K*q*q*int(k[1:])/121) if k[0]=="p" else q
        for k in e.CHANNELS}}


class PropagationTests(unittest.TestCase):
    def test_exact_stationary_and_courant(self):
        self.assertLess(sqrt(e.C2)*p.STEP/min(p.DX),1)
        self.assertAlmostEqual(sum(p.DX),e.L)
        self.assertEqual(p.N*p.STEP,e.DT)
        self.assertEqual(len(p.DX)+1,len(p.VOL))
        state = p.initial([840.,500.,500.,500.,500.])
        end, defect = p.propagate(state, 8.4e6, 500., [0.,0.])
        for k, v in end[2].items():
            self.assertAlmostEqual(v, state[2][k], delta=1e-5)
        self.assertLess(abs(defect),1e-5)

    def test_hidden_demand_history_affects_stock_despite_equal_endpoints(self):
        state = p.initial([840.,500.,500.,500.,500.])
        end, defect = p.propagate(state, 8.4e6, 500., [25.,0.])
        self.assertGreater(p.mass(state[0])-p.mass(end[0]), 100.)
        self.assertLess(abs(defect),1e-5)
        self.assertEqual(end[2]["q121"],500.)
        self.assertNotEqual(end[2]["q101"],500.)

    def test_no_hidden_or_future_data_and_pressure_freshness(self):
        first = packet(0)
        first["readings"]["p20"] = 1.
        with self.assertRaises(ValueError):
            next(p.run([first]))
        rows = [packet(i) for i in range(3)]
        for row in rows[1:]:
            row["readings"] = {k:v for k,v in row["readings"].items() if k[0]=="q"}
        stream = p.run(rows)
        self.assertEqual(next(stream),next(p.run([packet(0)])))
        one = next(stream)
        self.assertEqual(one["pressure_age_s"],1440)
        self.assertIsNotNone(one["targets"])
        self.assertIsNone(next(stream)["targets"])

    def test_recover_a_synthetic_boundary_curve(self):
        state = p.initial([840.,500.,500.,500.,500.])
        real = p.propagate(state,8.4e6,540.,[-10.,3.])[0]
        prior = p.propagate(state,8.4e6,540.,[0.,0.])[0]
        visible = {k:real[2][k] for k in e.CHANNELS}
        updated, _, diag = p.infer(state, packet(0)["readings"], visible)
        self.assertGreater(diag["gram_det_over_trace2"],0.)
        self.assertLess(abs(updated[2]["q101"]-real[2]["q101"]),
                        abs(prior[2]["q101"]-real[2]["q101"]))
