import unittest
from math import sqrt

import conditional as c
import estimate as e
from score_conditional import groups


class ConditionalTests(unittest.TestCase):
    def test_constant_flow_sensitivity_and_zero_update(self):
        q = 500.
        p = [sqrt(8.4e6**2 - e.K*q*q*i/121) for i in range(122)]
        model = c.sensitivity({c.P:p, c.Q:[q]*122})
        data = {k:model[k][0] for k in e.CHANNELS}
        results = c.update(model, data)
        for k in e.TARGETS:
            i = int(k[1:])
            self.assertEqual(results[k][0], model[k][0])
            expected = 1 if k[0] == "q" else -e.K*q*(i/121)/p[i]
            self.assertAlmostEqual(sum(model[k][1][1:]), expected)
        data["p81"] += 500
        self.assertNotEqual(c.update(model, data)["q60"][0], q)

    def test_distinct_ramps_and_restart(self):
        self.assertEqual([i for i in range(60) if "up" in groups(1440*(i+1))], [15,16,17])
        self.assertEqual([i for i in range(60) if "down" in groups(1440*(i+1))], [37,38,39])
        with self.assertRaisesRegex(ValueError, "forecast origin"):
            list(c.prior([]))

    def test_exact_prior_cannot_claim_pressure_gain(self):
        from audit import observations
        from score_conditional import score

        samples = []
        for n in range(1, 61):
            t = n * 1440
            q = 400 + min(200, max(0, min(t - 21600, 57600 - t)/18))
            p = [sqrt(8.4e6**2 - e.K*q*q*i/121) for i in range(122)]
            samples.append({"time_s":t, c.P:p, c.Q:[q]*122})
        runs = [dict(restart_sha256=c.RESTART, stride=s, dt_s=t)
                for s,t in [(1,20),(1,10),(1,5),(2,5)]]
        runs[-1].update(accepted_steps=16992, rejected_steps=0, max_balance_kg=0,
                        samples=samples[1:])
        visible = list(observations(samples))
        corrected = list(c.predict(visible, runs))
        protected = list(e.run(visible))
        result = score(corrected, protected, samples)
        self.assertFalse(result["pressure_gain"])
        self.assertEqual(result["common"]["raw"]["q20"]["maximum"], 0)
        self.assertEqual(result["up"]["combined"]["q60"]["n"], 3)
