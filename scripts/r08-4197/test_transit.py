"""Regression and refusal checks from a verified K ledger and transit trial logs."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
import xml.etree.ElementTree as ET

from cut import operating_margins
from transit import (BATCH, CDF, CUT, FIRST, GAUGE, PA, SECOND, bundle, encode, grouped,
                     initialize, measure, read_step, required_active, restart, start_l, verify)

EVIDENCE = None


class Direction(unittest.TestCase):
    def test_explicit_direction_is_not_implicit_activation(self):
        valve = ET.Element("controlValve", id="v", mode="active", value="1")
        cdf = [[[valve]]]
        self.assertEqual(required_active(cdf), {"v"})
        for direction in ("0", "1"):
            valve.set("flowDirection", direction)
            self.assertEqual(required_active(cdf), set())


class Transit(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if EVIDENCE is None:
            raise unittest.SkipTest("supply DAT ROOT_K OUT")
        dat, root, out = EVIDENCE
        cls.dat, cls.out = dat, out
        source, parent, local, groups, tree, pipes, pair, zone = initialize(dat, root)
        warm, _, old = start_l(source, parent, zone, tree, pipes, pair)
        cls.source, cls.parent, cls.tree, cls.pipes = source, parent, tree, pipes
        cls.warm, cls.trial = warm, read_step(out / "L", parent, warm, "L")
        touched = [tree | pair, pipes | {CUT, "shortPipe_317"}, pipes]
        cls.local = [prior | extra | zone[i] for i, (prior, extra) in enumerate(zip(local, touched))]
        cls.groups = groups + [[FIRST], zone[3]]
        cls.context = old, cls.local, cls.groups, tree, pipes

    def test_isolation(self):
        self.assertIn(GAUGE, self.tree)
        self.assertEqual((len(self.tree), len(self.pipes)), (7, 6))
        self.assertEqual(self.warm["targets"][FIRST], 4653325)
        self.assertEqual(self.warm["targets"][SECOND], 1156325)
        self.assertEqual(self.warm["flow"][CUT], 0)
        report = verify(self.source, self.parent, self.trial, *self.context)
        self.assertTrue(report["verified"])
        self.assertFalse(report["effect"])
        self.assertTrue(report["floating_set_changed"] and report["reference_ids_preserved"])
        self.assertEqual(report["isolated_reference_pa"], PA)
        self.assertEqual(report["isolated_peak_kg_s"], 0)
        self.assertEqual(report["isolated_injection_kg_s"], 0)
        self.assertAlmostEqual(report["through_kg_s"][0], 0.2331869934475)
        self.assertEqual((report["node_violations"], report["pipe_violations"]), (396, 1179))
        self.assertEqual(report["impact"]["worst_node"], "sink_924")
        self.assertLess(report["impact"]["worst_margin_change_pa"], -1827)

    def test_wrong_gauge_or_wrong_partition(self):
        trial = deepcopy(self.trial)
        trial[1]["p"][GAUGE] += 2
        report = verify(self.source, self.parent, trial, *self.context)
        self.assertFalse(report["verified"])
        with self.assertRaisesRegex(ValueError, "2274 split"):
            verify(self.source, self.parent, self.trial, *self.context[:3], self.tree - {GAUGE}, self.pipes)

    def test_residual_routes(self):
        zones = bundle(self.dat, self.source, BATCH["M"])
        warm, plan, _ = grouped(self.source, self.trial, zones)
        first, second = plan["detours"]["valve_420"]
        self.assertIn(("controlValve_99", -1), first[1])
        self.assertIn(("controlValve_54", -1), second[1])
        self.assertEqual(warm["flow"]["controlValve_99"], 0)
        self.assertAlmostEqual(first[0]+second[0], abs(self.trial[1]["flow"]["valve_420"]))
        self.assertTrue(all(warm["flow"][k] == 0 for k in warm["closed_elements"]))
        with self.assertRaisesRegex(ValueError, "duplicated control"):
            grouped(self.source, self.trial, zones*2)

    def test_1063_alone(self):
        zones = bundle(self.dat, self.source, BATCH["M"])
        warm, _, old = grouped(self.source, self.trial, zones)
        trial = read_step(self.out / "M", self.trial, warm, "M")
        local = [prior | zones[0][i] for i, prior in enumerate(self.local)]
        groups = self.groups + [zones[0][3]]
        report = verify(self.source, self.trial, trial, old, local, groups, self.tree, self.pipes)
        self.assertFalse(report["verified"])
        self.assertEqual(report["inlet_pressure_violations"], ["sink_1009"])
        self.assertEqual(report["new_pressure_violations"], [])
        self.assertAlmostEqual(report["pressure_sink_924_pa"], 691640.254, places=2)
        self.assertEqual([k for k in sorted(zones[0][0]) if self.source[2].get(k, 0) < 0],
                         ["sink_291", "sink_559"])
        self.assertTrue(report["cut_service"])
        changed = deepcopy(trial)
        changed[1]["injection"]["sink_291"] *= 1.00001
        report = verify(self.source, self.trial, changed, old, local, groups, self.tree, self.pipes)
        self.assertFalse(report["cut_service"])

    def test_batch(self):
        cuts = {}
        for case in ("M4", "M5", "M5b"):
            zones = bundle(self.dat, self.source, BATCH[case], case.endswith("b"))
            warm, plan, _ = grouped(self.source, self.trial, zones)
            cuts[case] = set(plan["added_closed"])
            self.assertEqual(plan["node_violations"], 109 if case == "M4" else 132)
            self.assertEqual(plan["pipe_violations"], {"M4": 421, "M5": 527, "M5b": 531}[case])
            head, data, end = self.trial
            self.assertTrue(measure((head, {**data, **warm}, end), *self.source)[0]["balance"])
            self.assertEqual(encode(warm), (self.out / case / "sector.json").read_bytes())
        self.assertEqual(cuts["M5"] - cuts["M5b"], {"valve_379", "valve_408", "valve_417"})
        self.assertEqual(cuts["M5b"] - cuts["M4"], {"valve_170"})

    def batch_result(self, case):
        warm, _, old, zones = restart(self.dat, self.source, self.trial, case)
        trial = read_step(self.out / case, self.trial, warm, "M")
        local = [prior.union(*(z[i] for z in zones)) for i, prior in enumerate(self.local)]
        groups = self.groups + [z[3] for z in zones]
        active = required_active(ET.parse(self.dat / CDF).getroot()) & set(warm["new_ports"])
        groups.extend([k] for k in sorted(active))
        return verify(self.source, self.trial, trial, old, local, groups, self.tree, self.pipes)

    def test_batch_refusals(self):
        for case in ("M4", "M5b"):
            report = self.batch_result(case)
            self.assertTrue(report["hydraulic_checks"])
            self.assertFalse(report["verified"] or report["reference_ids_preserved"])
            self.assertEqual(report["impact"]["worst_node"], "sink_315")
            change, = report["impact"]["changed_islands"]
            self.assertEqual(change["representative"], "innode_3133")
            self.assertGreater(change["cut"]["controlValve_78"]["closed_margin_pa"], 423)
            self.assertEqual(report["node_violations"], 287 if case == "M4" else 264)
        rejected = self.batch_result("M5")
        self.assertFalse(rejected["verified"])
        self.assertEqual(rejected["refusal"]["status"], "ill_posed")
        self.assertEqual(rejected["refusal"]["objects"], ["innode_1072"])

    def test_restart_changes_only_initial_pressures(self):
        prior, *_ = restart(self.dat, self.source, self.trial, "M5b")
        warm, *_ = restart(self.dat, self.source, self.trial, "M5r")
        self.assertEqual({k for k in warm if warm[k] != prior[k]}, {"p"})
        self.assertEqual({k for k in warm["p"] if warm["p"][k] != prior["p"][k]},
                         {"innode_3133", "innode_4"})
        self.assertEqual(warm["p"]["innode_3133"], 10101325)
        mandatory = required_active(ET.parse(self.dat / CDF).getroot())
        self.assertIn("controlValve_86", mandatory)
        self.assertTrue(mandatory.isdisjoint({"controlValve_69", "controlValve_77", FIRST}))
        with self.assertRaisesRegex(ValueError, "unsupported port"):
            bundle(self.dat, self.source, ["137"])

    def test_reference_recovered(self):
        for case, nodes, pipes in (("M5r", 264, 648), ("M6r", 260, 626), ("M7t", 236, 615)):
            report = self.batch_result(case)
            self.assertTrue(report["verified"] and report["effect"])
            self.assertTrue(report["reference_ids_preserved"])
            self.assertEqual(report["mode_78"], {"closing_boundary": "wide_open"})
            self.assertAlmostEqual(report["closure_gap_78_pa"], 0, places=5)
            self.assertEqual((report["node_violations"], report["pipe_violations"]), (nodes, pipes))
        for case in ("M7r", "M8r"):
            report = self.batch_result(case)
            self.assertFalse(report["verified"])
            self.assertEqual(report["refusal"]["objects"], ["innode_53"])

    def test_collective_seed(self):
        warm, plan, _, _ = restart(self.dat, self.source, self.trial, "M10c")
        self.assertEqual(warm["flow"]["valve_251"], 0)
        self.assertGreater(warm["flow"]["compressorStation_12"], 0)
        self.assertEqual(len(plan["deferred_internal_closures"]), 11)
        self.assertEqual((plan["node_violations"], plan["pipe_violations"]), (214, 565))
        for key in ("controlValve_31", "controlValve_35"):
            e = deepcopy(self.source[1][key])
            upstream, downstream = warm["p"][e.get("from")], warm["targets"][key]
            self.assertEqual(operating_margins(e, upstream, downstream)["drop_lower"],
                             upstream-downstream)
            e.find("{*}dragFactorIn").set("value", "0.001")
            with self.assertRaisesRegex(ValueError, "terminal drag"):
                operating_margins(e, upstream, downstream)

    def test_switched_regulators(self):
        warm, plan, _, zones = restart(self.dat, self.source, self.trial, "N9")
        self.assertIn("sink_892", zones[-2][0])
        self.assertLess(self.trial[1]["flow"]["controlValve_3"], 0)
        self.assertEqual(set(plan["bypass_to_service"]), {"controlValve_3", "controlValve_11"})
        for zone, key in zip(zones[-2:], ("controlValve_3", "controlValve_11")):
            self.assertEqual(zone[3], [key])
            outlet = sum(self.trial[1]["injection"][n] for n in zone[0])
            self.assertGreater(warm["flow"][key], 0)
            self.assertAlmostEqual(warm["flow"][key], -outlet, places=11)

    def test_grouped_decisions(self):
        for case, key in (("M8t", "controlValve_28"), ("M11c", "controlValve_31"),
                          ("N13", "controlValve_31")):
            report = self.batch_result(case)
            self.assertFalse(report["verified"])
            self.assertEqual(report["refusal"]["status"], "ill_posed")
            self.assertIn(key, report["refusal"]["objects"])
        report = self.batch_result("M8c")
        self.assertTrue(report["verified"])
        self.assertEqual((report["node_violations"], report["pipe_violations"]), (213, 615))
        report = self.batch_result("M10c")
        self.assertTrue(report["hydraulic_checks"])
        self.assertFalse(report["verified"] or report["reference_ids_preserved"])
        change, = report["impact"]["changed_islands"]
        self.assertEqual(change["representative"], "innode_978")
        self.assertFalse(change["floating"])

    def test_switched_results(self):
        for case, nodes, pipes in (("N9", 227, 565), ("N10", 204, 565), ("N12", 173, 564)):
            report = self.batch_result(case)
            self.assertTrue(report["verified"] and report["effect"])
            self.assertEqual((report["node_violations"], report["pipe_violations"]), (nodes, pipes))
            self.assertEqual(report["impact"]["worst_node"], "sink_670")
            self.assertEqual(len(report["impact"]["outside_technical_limits"]), 12)
            self.assertEqual(set(report["impact"]["outside_flow"]),
                             {"controlValve_1", "controlValve_8", "controlValve_12"})
            for key in ("controlValve_3", "controlValve_11"):
                self.assertTrue(report["ports"][key]["active"])
            self.assertFalse(report["impact"]["entered"] or report["new_pressure_violations"])
            self.assertLess(report["pressure_sink_892_pa"], 951325)
            if case == "N12":
                self.assertAlmostEqual(report["pressure_sink_892_pa"], 748903.707, places=2)
                self.assertTrue(report["ports"]["controlValve_31"]["active"])
                self.assertTrue(report["ports"]["controlValve_35"]["active"])


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("test_transit.py DAT ROOT_K OUT")
    EVIDENCE = list(map(Path, sys.argv[1:]))
    unittest.main(argv=[sys.argv[0]])
