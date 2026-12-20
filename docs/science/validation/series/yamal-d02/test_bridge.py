import unittest
from unittest.mock import patch

import bridge
import estimate as e
import propagate as model


class PressureOnly(unittest.TestCase):
    def setUp(self):
        p = [8.4e6] * len(model.GRID)
        q = [400.] * len(model.DX)
        self.start = (p, q, {"q121": 400., "p0": 8.4e6, "p81": 8.4e6, "p121": 8.4e6})
        self.old = {"p0": 8.4e6, "p81": 8.4e6, "p121": 8.4e6}

    def test_recovers_linear_withdrawal(self):
        for target in (390., 420.):
            expected = model.propagate(self.start, 8.4e6, target, [0., 0.])[0]
            current = {k: expected[2][k] for k in e.CHANNELS if k.startswith("p")}
            updated, variances, diagnostic = bridge.infer(self.start, self.old, current)
            self.assertAlmostEqual(updated[2]["q121"], target, places=4)
            self.assertEqual(diagnostic["status"], "pressure_only")
            self.assertFalse(variances)
            self.assertLess(abs(diagnostic["balance_kg"]), 1.e-5)

    def test_missing_previous_gauges_does_not_invent_an_increment(self):
        _, _, d = bridge.infer(self.start, {}, self.old)
        self.assertEqual(d["status"], "held_demand")

    def test_constant_response_refused(self):
        with patch.object(model, "propagate", return_value=(self.start, 0.)):
            with self.assertRaisesRegex(ValueError, "no pressure sensitivity"):
                bridge.infer(self.start, self.old, self.old)
