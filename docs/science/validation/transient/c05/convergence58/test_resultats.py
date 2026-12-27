"""Contrôles croisés des rapports publiés. Aucun binaire ni corpus requis."""
import json
import unittest

from diagnostic import HERE, bank


class Reports(unittest.TestCase):
    def setUp(self):
        def read(name):
            return json.loads((HERE / name).read_bytes())
        self.days = read("campagne.json")
        self.pockets = read("poches.json")
        self.pilot = read("pilote.json")[0]
        self.launch = read("lanceur.json")
        self.stock = read("../stock58/resultats.json")

    def test_fixed_command_grids(self):
        self.assertEqual(self.days["grids_s"], list(bank.GRIDS))
        self.assertEqual(self.launch["manifest"], bank.digest(bank.HERE / "entrees.json"))
        self.assertEqual(self.days["inputs_sha256"], self.launch["manifest"])
        self.assertEqual(set(self.days["cases"]), set(bank.CODES))
        historic = json.loads((bank.HERE / "corrige.json").read_bytes())["cases"]
        pairs = [f"{a}-{b}" for a, b in zip(bank.GRIDS, bank.GRIDS[1:])]
        for code, case in self.days["cases"].items():
            self.assertEqual(case["initial_sha256"], historic[code]["initial_sha256"])
            self.assertEqual(len(case["days"]), 8)
            for law in bank.LAWS:
                ref = case["refinement"][law]
                self.assertEqual(list(ref["pairs"]), pairs)
                for group, key in [("all_nodes", "max_pa"), ("moving_nodes", "rms_pa")]:
                    values = [row[group][key] for row in ref["pairs"].values()]
                    self.assertTrue(all(b < a for a, b in zip(values, values[1:])))
                for row in ref["pairs"].values():
                    self.assertEqual(row["all_nodes"]["compared"], 4197 * 24)
                    self.assertGreater(row["moving_nodes"]["compared"], 0)
                for grid in bank.GRIDS:
                    day = case["days"][f"j{code}-{grid}-{law}.json"]
                    self.assertEqual(day["last_s"], 86400)
                    self.assertTrue(day["gates"]["limits_and_mass"])
                    self.assertLessEqual(day["recomputed_max_balance_kg"], 1e-7)
                    if grid == 300:
                        self.assertLess(day["elapsed_s"], 300)
                        self.assertGreaterEqual(abs(day["stock_change_kg"]), 1)
        self.assertFalse(self.days["gates_pass"])

    def test_pocket_evidence_excludes_the_failing_pilot(self):
        self.assertFalse(self.pilot["endpoint_checks_pass"])
        self.assertGreater(self.pilot["max_rise_pa"], 9.)
        days = {k: v for c in self.days["cases"].values() for k, v in c["days"].items()}
        self.assertCountEqual([row["trace"] for row in self.pockets], days.keys())
        for row in self.pockets:
            day = days[row["trace"]]
            self.assertNotEqual(row["sha256"], self.pilot["sha256"])
            self.assertEqual(row["sha256"], day["sha256"])
            self.assertEqual(row["observed_steps"], day["observed_steps"])
            self.assertEqual(row["gates"], day["gates"])
            self.assertTrue(row["endpoint_checks_pass"])
            self.assertEqual(row["positive_increments"], 0)

    def test_restoration_is_a_separate_set_of_runs(self):
        self.assertCountEqual([(r["code"], r["law"]) for r in self.stock["runs"]],
                              [(c, law) for c in bank.CODES for law in bank.LAWS])
        for run in self.stock["runs"]:
            code, law = run["code"], run["law"]
            fixed = self.days["cases"][code]["days"][f"j{code}-300-{law}.json"]
            self.assertEqual(run["provenance"], self.launch)
            self.assertEqual(fixed["sha256"], run["baseline"]["sha256"])
            for trial in run["trials"]:
                self.assertEqual(trial["prefix_sha256"], run["baseline"]["prefix_sha256"])
                self.assertNotEqual(trial["sha256"], fixed["sha256"])
                self.assertTrue(trial["gates"]["limits_and_mass"])
            last = run["trials"][-1]
            self.assertLess(abs(last["stock_change_kg"]), 1)
            self.assertLess(last["elapsed_s"], 300)
