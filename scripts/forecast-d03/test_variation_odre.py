"""Contrôles du rapprochement des mesures publiques avec les prévisions."""

import unittest
from unittest.mock import patch

from forecast import Estimate, HOUR, Observation, Prediction
from protocol26 import START, STOP, ZONE, origins
import variation_odre as reader


class Comparison(unittest.TestCase):
    def setUp(self):
        self.t = next(origins(START, STOP, ZONE))
        self.obs = [Observation(self.t, self.t + 2 * HOUR, 4.)]
        self.point = Prediction(self.t, self.t, Estimate(3., self.t), 2., 4., self.t)
        self.archive = dict(issue_utc=self.t.isoformat(), received_utc=self.obs[0].received.isoformat(),
                            actual="4", point="6", baseline_low="5", baseline_high="7")

    def compare(self, rows):
        with patch.object(reader, "peak", return_value=4.), patch.object(
            reader, "walk_forward", return_value=[self.point]
        ), patch.dict(reader.PLAN, hours=1):
            return reader.compare(self.obs, rows)

    def test_equal_threshold_is_a_peak_and_intervals_are_closed(self):
        result = self.compare([self.archive])
        self.assertEqual(result["peaks"]["pairs"], 1)
        self.assertEqual(result["all"]["variation"]["mae_mwh"], 1.)
        self.assertEqual(result["all"]["variation"]["coverage"], 1.)
        self.assertEqual(result["all"]["baseline"]["winkler_mwh"], 22.)

    def test_rejects_misaligned_archive(self):
        for key in ("issue_utc", "received_utc", "actual"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.compare([{**self.archive, key: "9"}])
        with self.assertRaises(ValueError):
            self.compare([])

    def test_rejects_future_calibration(self):
        self.point = Prediction(self.t, self.t, Estimate(3., self.t), 2., 4., self.t + HOUR)
        with self.assertRaisesRegex(ValueError, "Fuite"):
            self.compare([self.archive])
