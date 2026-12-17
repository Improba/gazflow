import unittest

from audit_losses import SECTION_IDS, loss_decision


class DecisionTests(unittest.TestCase):
    def test_strict_bound_and_consecutive_confirmation(self):
        state = dict.fromkeys(SECTION_IDS, 0)
        same = {"amont": {"L": 0.30, "U": 0.38}, "aval": None, "milieu": None}
        self.assertIsNone(loss_decision(same, state, 0.30, 2))
        self.assertEqual(state["amont"], 0)
        above = {**same, "amont": {"L": 0.31, "U": 0.39}}
        self.assertIsNone(loss_decision(above, state, 0.30, 2))
        self.assertIsNone(loss_decision(same, state, 0.30, 2))
        self.assertIsNone(loss_decision(above, state, 0.30, 2))
        self.assertEqual(loss_decision(above, state, 0.30, 2),
                         {"candidates": ["amont", "aval", "milieu"], "resolved": None})

    def test_possible_observed_and_unobserved_candidates(self):
        state = dict.fromkeys(SECTION_IDS, 0)
        evidence = {"amont": None, "aval": {"L": 0.5, "U": 0.6}, "milieu": {"L": 0.2, "U": 0.4}}
        self.assertEqual(loss_decision(evidence, state, 0.30, 1),
                         {"candidates": ["amont", "aval", "milieu"], "resolved": None})
        returned = {"amont": {"L": 0.1, "U": 0.2}, "aval": evidence["aval"],
                    "milieu": {"L": 0.2, "U": 0.30}}
        self.assertEqual(loss_decision(returned, state, 0.30, 1),
                         {"candidates": ["aval"], "resolved": "aval"})
