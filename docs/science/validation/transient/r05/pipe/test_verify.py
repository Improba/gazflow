"""Small exact ledgers. Deliberately corrupt the port, profile and contact."""
from copy import deepcopy
import unittest

from reference import exact
from verify import analyze, audit


def ledger():
    def points(t):
        values = []
        for i in range(5):
            p, q, _, _ = exact(t, i/4, "depletion")
            values.append(dict(pressure_pa_abs=p, density_kg_m3=p/150000, mass_flow_kg_s=q))
        return values
    steps = []
    for t in range(300, 5401, 300):
        p, q, tank, pipe = exact(t, 0, "depletion")
        steps.append(dict(time_s=t, tank_kg=tank, tank_pa_abs=p, linepack_kg=pipe,
                          injected_kg=600., transferred_kg=1200., inlet_kg_s=q, outlet_kg_s=5.,
                          pipe_balance_kg=0., total_balance_kg=0., profile=points(t), trials=3,
                          contact=None))
    steps[-1]["contact"] = dict(time_s=5400., earliest_s=5399.95, latest_s=5400.,
                                constraints=["minimum_inventory"])
    return dict(case="depletion", cells=4, step_s=300., steps=steps, initial=points(0.))


class LedgerTests(unittest.TestCase):
    def test_exact_case_and_counterexample(self):
        result = analyze(ledger())
        self.assertEqual(result["final"]["transferred_kg"], 21600.)
        self.assertEqual(result["final"]["delivered_kg"], 27000.)
        self.assertEqual(result["wrong_model_kg_at_3600s"], -3600.)

    def test_balance_contact_and_missing_step(self):
        correct = ledger()
        for key, bad in [("transferred_kg", 1500.), ("inlet_kg_s", 5.), ("contact", None),
                         ("linepack_kg", 0.), ("tank_kg", 7201.), ("time_s", 5399.),
                         ("total_balance_kg", .01), ("outlet_kg_s", float("nan"))]:
            changed = deepcopy(correct)
            changed["steps"][-1][key] = bad
            with self.assertRaises(ValueError, msg=key):
                analyze(changed)
        with self.assertRaises(ValueError):
            audit([correct]*7)
        correct["steps"].pop()
        with self.assertRaises(ValueError):
            analyze(correct)

    def test_mutated_interior_density_and_contact_uncertainty(self):
        changed = ledger()
        changed["steps"][0]["profile"][1]["density_kg_m3"] += 1.
        with self.assertRaises(ValueError):
            analyze(changed)
        changed = ledger()
        changed["steps"][-1]["contact"]["earliest_s"] = 5399.5
        with self.assertRaises(ValueError):
            analyze(changed)
