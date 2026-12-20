"""Contrôles ciblés du filtre et des limites du modèle causal."""

import unittest

from predict import fit_affine, flow_rows, heads, pressure, rolling_mean


class CausalTest(unittest.TestCase):
    def test_filter_starts_on_each_independent_window_and_uses_only_prefix(self):
        self.assertEqual(rolling_mean([1, 2, 4], length=2), [1, 1.5, 3])
        self.assertEqual(rolling_mean([1, 2, 4, 600], length=2)[:3], [1, 1.5, 3])

    def test_pressure_ramp_is_applied_as_an_upstream_delta(self):
        self.assertEqual(pressure({'PS7': [1e6] * 3}, 9), [1_300_000, 1_300_000, 1_300_010])

    def test_inversion_of_differential_refused(self):
        values = {key: [2e6] for key in ('PS3', 'PS4', 'PS5', 'PS9', 'PS10', 'PS12')}
        with self.assertRaisesRegex(ValueError, 'Chute de pression'):
            heads(values, 0)

    def test_nonphysical_slope_refused(self):
        self.assertEqual(fit_affine([1, 2, 3], [3, 5, 7]), (1, 2))
        with self.assertRaisesRegex(ValueError, 'Pente'):
            fit_affine([1, 2, 3], [7, 5, 3])

    def test_extrapolation_is_flagged_and_uncertainty_can_grow(self):
        rows = list(flow_rows(([1, 3], [1, 3]), [(0, 1), (0, 1)],
                              [[(0, 1.1), (0, 1.1)], [(0, 0.9), (0, 0.9)]],
                              [(0.8, 1.2), (0.8, 1.2)], 0.25))
        self.assertEqual([row[0] for row in rows], [1, 3])
        self.assertEqual([row[2] for row in rows], [False, True])
        self.assertGreater(rows[1][1], rows[0][1])


if __name__ == '__main__':
    unittest.main()
