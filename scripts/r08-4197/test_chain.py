"""Conservation, XML boundaries and admissible detours for cumulative trials."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

from chain import catalog, corpus, detours, extend, parse, prepare, read_step, replay
from cut import PORTS, assess, measure

EVIDENCE = None


class Chain(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if EVIDENCE is None:
            raise unittest.SkipTest("supply DAT I_LOG J_OUT [ROOT innode_114 ...]")
        dat, baseline, j, *_ = EVIDENCE
        cls.source = corpus(dat)
        cls.zones = catalog(dat, cls.source)
        parent = parse(baseline, "S")
        warm, _, *context = prepare(cls.source, parent)
        cls.trial = read_step(j, parent, warm, "J")
        if not assess(cls.source, parent, cls.trial, *context)["effect"]:
            raise ValueError("unaccepted J")
        cls.zone = cls.zones["innode_114"]
        cls.warm, cls.plan, _ = extend(cls.source, cls.trial, cls.zone)

    def test_terminal_sector(self):
        area, _, pipes, ports, closed, midpoint = self.zone
        self.assertEqual((len(area), len(pipes), midpoint), (207, 194, 721325))
        self.assertEqual(ports, ["controlValve_66", "controlValve_71", "controlValve_97"])
        self.assertEqual(closed, {"valve_82", "valve_209", "valve_210"})
        self.assertEqual((self.plan["node_violations"], self.plan["pipe_violations"]), (83, 157))
        self.assertNotIn("innode_689", self.zones)  # terminal drag instead of fixed losses
        self.assertIn("sink_433", self.zones["innode_100"][0])

    def test_conservative_start(self):
        head, data, end = self.trial
        for k in PORTS:
            self.assertEqual(self.warm["targets"][k], head["added_targets_pa"][k])
        self.assertTrue(all(self.warm["flow"][k] == 0 for k in self.warm["closed_elements"]))
        self.assertIn(("controlValve_4", -1), self.plan["detours"]["valve_209"])
        self.assertGreater(self.warm["flow"]["controlValve_4"], 0)
        altered = deepcopy(self.warm)
        altered["flow"]["controlValve_4"] = data["flow"]["controlValve_4"]
        result, _ = measure((head, {**data, **altered}, end), *self.source)
        self.assertFalse(result["balance"])

    def test_refuse_a_broken_path_or_reused_target(self):
        with self.assertRaises(ValueError):
            detours(self.source[1], self.trial[1]["flow"].copy(), set(self.source[1]), {"valve_209"})
        with self.assertRaises(ValueError):
            extend(self.source, self.trial, self.zones["innode_1059"])

    def test_results(self):
        if len(EVIDENCE) == 3:
            self.skipTest("supply ROOT and the replayed sectors")
        dat, baseline, j, root, *names = EVIDENCE
        results, accepted = replay(dat, baseline, j, root, names)
        self.assertEqual(accepted, all(row["result"]["effect"] for row in results.values()))
        first = next(iter(results.values()))["result"]
        if names[0] == "innode_114" and first["effect"]:
            self.assertEqual(first["impact"]["worst_node"], "sink_433")
            self.assertLess(first["impact"]["worst_margin_change_pa"], -7800)
            self.assertEqual(first["impact"]["entered"], [])
            self.assertIn("controlValve_91", first["impact"]["left"])
            if list(results)[1:2] == ["innode_100"] and results["innode_100"]["result"]["effect"]:
                nxt = results["innode_100"]["result"]["impact"]
                self.assertIn("controlValve_91", nxt["entered"])
                self.assertIn("controlValve_12", nxt["outside_flow"])
        last = list(results.values())[-1]["result"]
        if list(results)[:-1] == ["innode_114", "innode_100", "innode_1061", "innode_2664"]:
            if names[-1] in ("innode_2001", "innode_2716"):
                self.assertFalse(accepted)
                self.assertTrue(last["floating_set_changed"])
                island, = last["impact"]["changed_islands"]
                if names[-1] == "innode_2001":
                    self.assertEqual(island["representative"], "innode_3133")
                    self.assertTrue(island["floating"])
                else:
                    self.assertEqual(island["representative"], "innode_2274")
                    self.assertTrue(island["transit"])
                    self.assertIn("controlValve_110", last["impact"]["entered"])
        if accepted:
            self.assertEqual(list(results), names)
            self.assertFalse(last["unresolved_cut"] or last["new_pressure_violations"])
            self.assertTrue(last["service"] and last["balance"])
            if names == ["innode_114", "innode_100", "innode_1061", "innode_2664",
                         "innode_2106", "innode_1081", "innode_1181", "innode_2368"]:
                self.assertEqual((last["node_violations"], last["pipe_violations"]), (400, 1201))
                self.assertEqual(last["impact"]["worst_node"], "sink_924")
                self.assertEqual(len(last["impact"]["outside_technical_limits"]), 18)
                self.assertIn("controlValve_95", results["innode_2106"]["result"]["impact"]["entered"])
                self.assertIn("controlValve_95", results["innode_1081"]["result"]["impact"]["left"])
        elif "refusal" in last:
            self.assertTrue(last["refusal"]["reason"])


if __name__ == "__main__":
    if len(sys.argv) != 4 and len(sys.argv) < 6:
        raise SystemExit("test_chain.py DAT I_LOG J_OUT [ROOT innode_114 ...]")
    EVIDENCE = [*map(Path, sys.argv[1:5]), *sys.argv[5:]]
    unittest.main(argv=[sys.argv[0]])
