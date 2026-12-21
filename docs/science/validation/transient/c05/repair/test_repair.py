"""Public-corpus checks and numerical negative controls for the local reference."""
from copy import deepcopy
import os
from pathlib import Path
import unittest

from audit import BLOCKED, FLOWS, audit, decision_graphs, load, local, pipe_model


class Repair(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not (dat := os.environ.get("DAT")):
            raise RuntimeError("DAT must identify the complete GasLib corpus")
        cls.dat = Path(dat)
        cls.report = audit(cls.dat)
        cls.nodes, cls.links, cls.rates, decisions = load(cls.dat)
        cls.area, _, _, _ = decision_graphs(cls.links, decisions)

    def test_exact_minimum_group_choices(self):
        report = self.report
        hot = report["cases"]["hot_2476"]
        self.assertEqual(report["unmatched_cdf_ids"], ["valve_22"])
        self.assertEqual(report["area_413_node_count"], 36)
        self.assertEqual(set(hot["baseline_unreached"]), set(FLOWS) | {"sink_178"})
        self.assertEqual(hot["minimum_number_of_group_deviations_for_reachability"], 2)
        self.assertEqual(hot["minimum_sets_of_groups"],
                         [["dG_42", "dG_43"], ["dG_42", "dG_395"], ["dG_42", "dG_396"]])
        self.assertEqual(len(report["cases"]), 17)
        for key, case in report["cases"].items():
            if key != "hot_2476":
                self.assertEqual(case["minimum_number_of_group_deviations_for_reachability"], 1)
                self.assertEqual(case["minimum_sets_of_groups"], [["dG_43"], ["dG_395"], ["dG_396"]])
            self.assertEqual(set(case["only_413_with_needed_leaf_edit_unreached"]), set(FLOWS))

    def test_real_sector_three_pressure_intervals(self):
        case = self.report["cases"]["hot_2476"]["local_reference_by_inlet"]
        self.assertAlmostEqual(case[BLOCKED]["inflow_kg_s"], 0.2331869934475)
        self.assertEqual(case[BLOCKED]["outer_port_pressure_pa_abs"], (1251325., 10101325.))
        for key in ("valve_421", "valve_422"):
            lower, upper = case[key]["outer_port_pressure_pa_abs"]
            self.assertGreater(lower, 7e5)
            self.assertLess(upper, 16.2e5)
        for case in self.report["cases"].values():
            for inlet in case["local_reference_by_inlet"].values():
                self.assertLess(inlet["independent_pipe_pressure_difference_pa"], 1e-6)

    def test_below_and_above_tree_pressure_window(self):
        root = "innode_2716"
        (lower, upper), verify, _, _ = pipe_model(self.nodes, self.links, self.area, self.rates, root)
        verify((lower + upper)/2)
        for p in (lower - 1, upper + 1):
            with self.assertRaisesRegex(ValueError, "independent pressure check"):
                verify(p)

    def test_direct_feed_refused_at_twenty_bar(self):
        modified = self.nodes.copy()
        node = "innode_2721"
        modified[node] = deepcopy(self.nodes[node])
        modified[node].find("{*}pressureMin").set("value", "20")
        with self.assertRaisesRegex(ValueError, "empty supply interval"):
            local(modified, self.links, self.area, self.rates, "valve_421")

    def test_regulator_two_fixed_losses_and_flow_capacity(self):
        modified = self.links.copy()
        modified[BLOCKED] = deepcopy(self.links[BLOCKED])
        modified[BLOCKED].find("{*}flowMax").set("value", "0.5")
        with self.assertRaisesRegex(ValueError, "regulator pressure/flow range"):
            local(self.nodes, modified, self.area, self.rates, BLOCKED)

        witness = self.report["cases"]["hot_2476"]["local_reference_by_inlet"][BLOCKED]
        pressure = witness["pressure_witness_pa_abs"]
        self.assertEqual(pressure["innode_3188"], pressure["innode_3169"])
        for high, low in (("innode_3189", "innode_3188"), ("innode_3169", "innode_3168")):
            self.assertGreater(pressure[high] - pressure[low], 150000)

    def test_friction_increases_required_supply_pressure(self):
        (normal, _), _, _, _ = pipe_model(self.nodes, self.links, self.area, self.rates, "innode_3168")
        slow = {k: rate/1000 for k, rate in self.rates.items()}
        (near_hydrostatic, _), _, _, _ = pipe_model(self.nodes, self.links, self.area, slow, "innode_3168")
        self.assertGreater(normal - near_hydrostatic, 40)


if __name__ == "__main__":
    unittest.main()
