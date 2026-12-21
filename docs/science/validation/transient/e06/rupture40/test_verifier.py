"""Contrôles négatifs du bilan de l'expérience ramifiée."""
import unittest
from verifier import balances, convergence, LENGTH, REST


class Accounts(unittest.TestCase):
    def setUp(self):
        # Resting gas with identical pressure impulse across every face.
        self.states = {}
        for i, length in enumerate(LENGTH):
            initial = [x*length for x in REST]
            self.states["split", 64, .5, i] = [.2, *initial, 0., .5, 0., 0., .5, 0., 1., 1., 1., 0.]

    def test_external_balance_cannot_mask_interface_discrepancy(self):
        balances(self.states)
        # Two opposite errors leave the total external mass unchanged.
        a = self.states["split", 64, .5, 2]
        b = self.states["split", 64, .5, 3]
        a[1] += .01
        b[1] -= .01
        with self.assertRaises(ValueError):
            balances(self.states)

    def test_shared_flows_and_sources_are_checked(self):
        # Change the flux, compensate with stored mass in the same daughter.
        # Each pipe now closes separately but the node and the whole side fail.
        a = self.states["split", 64, .5, 2]
        a[1] += .01
        a[4] += .01
        with self.assertRaises(ValueError):
            balances(self.states)
        self.setUp()
        self.states["split", 64, .5, 1][13] = .1
        with self.assertRaises(ValueError):
            balances(self.states)

    def test_non_decreasing(self):
        with self.assertRaises(ValueError):
            convergence([3., 1., 1.])


if __name__ == "__main__":
    unittest.main()
