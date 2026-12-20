import copy
import unittest

from compare import P, Q, RUNS, compare, difference, validate


class Yamal(unittest.TestCase):
    def setUp(self):
        self.samples = []
        for i in range(2, 61):
            t = i * 1440
            flow = 400 + min(200, max(0, min(t - 21600, 57600 - t) / 18))
            self.samples.append({"time_s": t, P: [8.4e6] * 122, Q: [flow] * 122})

    def test_alignment(self):
        validate(self.samples, "published")
        self.samples[1]["time_s"] += 1
        with self.assertRaises(ValueError):
            validate(self.samples, "published")

    def test_wrong_nomination(self):
        self.samples[-1][Q][-1] = 401.52
        with self.assertRaises(ValueError):
            validate(self.samples, "published")

    def test_interior_maximum(self):
        shifted = copy.deepcopy(self.samples)
        shifted[2][P][55] += 3000
        delta = difference(shifted, self.samples, .25)
        self.assertEqual((delta[P]["point"], delta[P]["time_s"]), (55, 5760))
        self.assertFalse(delta["within"])
        self.assertTrue(difference(shifted, self.samples)["within"])

    def test_no_pass_for_incomplete_runs(self):
        runs = [dict(restart_sha256="hash", duration_s=1, stride=s, dt_s=t, accepted_steps=84960//t,
                     rejected_steps=0, max_balance_kg=0, samples=self.samples) for s, t in RUNS]
        self.assertTrue(compare(runs, self.samples, "hash")["passed"])
        runs[-1]["error"] = "stopped"
        runs[-1].pop("samples")
        self.assertFalse(compare(runs, self.samples, "hash")["passed"])
        with self.assertRaises(ValueError):
            compare(runs[:-1], self.samples, "hash")
