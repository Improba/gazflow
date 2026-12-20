"""Analytical, causality and rank tests, no access to the snapshot corpus."""
import unittest
from math import sqrt

import estimate as e


def steady(q=400):
    return {k: (sqrt(8.4e6**2 - e.K * q*q * int(k[1:])/121) if k[0] == "p" else q)
            for k in e.CHANNELS}


def packets(*series):
    return [dict(time_s=e.DT*(i+1), readings=d) for i, d in enumerate(series)]


class ObserverTests(unittest.TestCase):
    def test_exact_darcy_and_rank(self):
        for q in (400, 600):
            data = steady(q)
            out = list(e.run(packets(data, data)))[1]
            self.assertIsNone(out["alarm"])
            for method in ("snapshot", "window"):
                for key, (x, radius) in out[method]["targets"].items():
                    expected = q if key[0] == "q" else sqrt(8.4e6**2 - e.K*q*q*int(key[1:])/121)
                    self.assertAlmostEqual(x, expected, delta=1e-5)
                    self.assertGreater(radius, 0)
            for field in ("p", "q"):
                alone = {k: v for k, v in data.items() if k.startswith(field)}
                with self.assertRaisesRegex(ValueError, "rank loss"):
                    e.fit([[840]+[q]*4], [alone])

    def test_weighted_measurements_and_derivatives(self):
        state = [840., 420., 440., 490., 530.]
        data = {k: e.measure(state, k)[0] for k in e.CHANNELS}
        for key in e.CHANNELS + e.TARGETS:
            _, row = e.measure(state, key)
            for i, expected in enumerate(row):
                left, right = state.copy(), state.copy()
                left[i] -= .01
                right[i] += .01
                fd = (e.measure(right, key)[0] - e.measure(left, key)[0])/.02
                self.assertAlmostEqual(expected, fd, delta=1e-5)
        recovered, _ = e.fit([[840.] + [400.]*4], [data])
        for a, b in zip(state, recovered, strict=True):
            self.assertAlmostEqual(a, b, delta=1e-6)
        # With unchanged measured flows, a pressure change alters the inferred flow.
        data["p81"] += 2000.
        changed, _ = e.fit([state], [data])
        self.assertNotAlmostEqual(e.flow(changed, .5)[0], e.flow(state, .5)[0])

    def test_bias_loss_and_freshness(self):
        d = steady()
        bad = {**d, "p40": d["p40"] + 75000}
        q = {k:v for k,v in d.items() if k[0] == "q"}
        p = {k:v for k,v in d.items() if k[0] == "p"}
        reports = list(e.run(packets(bad, q, q, d, p)))
        self.assertEqual(reports[0]["alarm"], "p40")
        self.assertIsNone(reports[1]["snapshot"])
        self.assertEqual(reports[1]["window"]["pressure_age_s"], 1440)
        self.assertAlmostEqual(reports[1]["window"]["targets"]["q60"][0], 400.)
        for t in (2, 4):
            self.assertIsNone(reports[t]["snapshot"])
            self.assertIsNone(reports[t]["window"])

    def test_no_future_or_hidden_inputs(self):
        d = steady()
        prefix = list(e.run(packets(d, d)))
        self.assertEqual(prefix, list(e.run(packets(d, d, steady(550))))[:2])
        for wrong in ({"p60": 1.}, {"q0": float("nan")}, {"p0": True}, {"q81": -2}):
            with self.assertRaises(ValueError):
                list(e.run(packets({**d, **wrong})))
        with self.assertRaises(ValueError):
            list(e.run(packets(d, d)[1:]))
