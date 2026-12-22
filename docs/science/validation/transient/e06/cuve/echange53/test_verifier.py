"""Contrôler la lecture aux bords et la comparaison à l'archive sans lancer le moteur."""
from operator import ge, le
import unittest
from unittest.mock import Mock

from verifier import bracket, compare_at, verify_archive


class ReadingTests(unittest.TestCase):
    def setUp(self):
        self.grid = ([0., 1., 2.], [1., .5, .25])
        self.exact = Mock(return_value=.6)

    def test_interpolation_at_origin_between_samples_and_on_grid(self):
        self.assertEqual(bracket(self.grid, 0), (1., 1., 1.))
        self.assertEqual(bracket(self.grid, .5), (.5, 1., .75))
        self.assertEqual(bracket(self.grid, 2), (.25, .25, .25))

    def test_clear_edges_are_decided_from_the_grid(self):
        self.assertTrue(compare_at(self.grid, self.exact, .5, .4, ge))
        self.assertFalse(compare_at(self.grid, self.exact, .5, .4, le))
        self.exact.assert_not_called()

    def test_ambiguous_edges_use_the_exact_time(self):
        self.assertTrue(compare_at(self.grid, self.exact, .5, .65, le))
        self.assertFalse(compare_at(self.grid, self.exact, .5, .65, ge))
        self.assertEqual(self.exact.call_count, 2)
        self.exact.assert_called_with(.5)


class ArchiveTests(unittest.TestCase):
    def test_small_rounding_changes_are_accepted(self):
        verify_archive({"pressures": [.5 + 2e-7], "compatible": 2},
                       {"pressures": [.5], "compatible": 2})

    def test_pressure_regression_names_the_point(self):
        with self.assertRaisesRegex(ValueError, r"pressures\[0\]"):
            verify_archive({"pressures": [.500002]}, {"pressures": [.5]})

    def test_intersection_count_changes_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "compatible"):
            verify_archive({"compatible": 2}, {"compatible": 3})


if __name__ == "__main__":
    unittest.main()
