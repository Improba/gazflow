"""Small XML, seed and refusal checks. No network solve."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import Mock

from cut import (CLOSED, I, PORTS, SINK, assess, corpus, decisions, digest, encode, parse,
                 prepare, read_trial, sector, sha256)

EVIDENCE = None


class Cut(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not EVIDENCE:
            raise unittest.SkipTest("supply DAT I_LOG [OUT]")
        dat, baseline, *folder = EVIDENCE
        decisions(dat)
        cls.source = corpus(dat)
        cls.previous = parse(baseline, "S")
        cls.warm, cls.info, *cls.context = prepare(cls.source, cls.previous)
        cls.trial = None
        if folder:
            root, = folder
            if ((root / "sector.json").read_bytes() != encode(cls.warm)
                    or (root / "status").read_text().strip() != "0"):
                raise ValueError("invalid trial files")
            cls.trial = read_trial(root / "sector.log", cls.previous[0], cls.warm)

    def test_both_closures_needed_for_this_cut(self):
        for closed in [(), (CLOSED[0],), (CLOSED[1],)]:
            group = sector(*self.source[:2], closed)
            self.assertIn("innode_1067", group)
        self.assertNotIn("innode_1067", self.context[1])
        self.assertEqual(self.info["worst_node"], SINK)
        self.assertAlmostEqual(self.info["worst_node_pa"], -8873616.65, places=2)
        self.assertAlmostEqual(self.info["nominated_normal_m3_h"], 8687.87639, places=5)
        self.assertEqual(self.info["common_pa"], [301325, 701325])

    def test_routing(self):
        q = self.warm["flow"]
        for k in CLOSED:
            self.assertEqual(q[k], 0)
        self.assertAlmostEqual(sum(q[k] for k in PORTS), 2.00596025, places=8)
        self.assertEqual(self.warm["targets"][PORTS[0]], 501325)
        changed = deepcopy(self.warm)
        changed["flow"][CLOSED[0]] += 1
        self.assertNotEqual(digest(changed), digest(self.warm))

    def test_wrong_parent_and_unbalanced_mass(self):
        for field in ("control", "flow", "mode"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                previous = deepcopy(self.previous)
                if field == "control":
                    previous[0]["controls"] = "0"*64
                elif field == "flow":
                    previous[1]["flow"][CLOSED[0]] = 0
                else:
                    previous[1]["modes"][PORTS[0]]["mode"] = "outside_technical_limits"
                prepare(self.source, previous)

    def test_refusal_and_corrupted_header(self):
        parent = self.previous[0]
        start = dict(parent, case="J", previous_controls=I, closed_elements=list(CLOSED),
                     added_targets_pa=self.warm["targets"], controls="1"*64,
                     sector_input_sha256=sha256(encode(self.warm)).hexdigest(),
                     seed_sha256=digest(self.warm))
        stamp = dict(network_sha256=start["network"], boundaries_sha256=start["controls"],
                     solver_options=dict(continuity_tolerance=1e-12, relative_tolerance=1e-8))
        error = dict(status="not_converged", reason="fixture", model_stamp=stamp)
        end = dict(case="J", refusal=error)
        path = Mock()

        def run():
            path.read_text.return_value = ("R08-BEGIN " + json.dumps(start) + "\nR08-END " +
                json.dumps(end) + "\ntest result: ok. 1 passed; 0 failed;\n")
            trial = read_trial(path, parent, self.warm)
            return assess(self.source, self.previous, trial, *self.context)

        result = run()
        self.assertFalse(result["effect"])
        self.assertEqual(result["refusal"], error)
        stamp["network_sha256"] = "0"*64
        with self.assertRaises(ValueError):
            run()
        stamp["network_sha256"] = start["network"]
        start["closed_elements"].pop()
        with self.assertRaises(ValueError):
            run()

    def test_trial(self):
        if self.trial is None:
            self.skipTest("supply OUT to check J")
        result = assess(self.source, self.previous, self.trial, *self.context)
        if "refusal" in result:
            self.assertFalse(result["effect"])
            return
        self.assertTrue(result["effect"])
        self.assertEqual((result["node_violations"], result["pipe_violations"]), (513, 1465))
        self.assertTrue(all(result["ports"][k]["active"] for k in PORTS))
        self.assertAlmostEqual(result["pressure_pa"], 503453.72, places=2)
        altered = deepcopy(self.trial)
        altered[1]["flow"][CLOSED[0]] = 0.1
        self.assertFalse(assess(self.source, self.previous, altered, *self.context)["effect"])
        altered = deepcopy(self.trial)
        altered[1]["node_density"][SINK] += 0.01
        with self.assertRaises(ValueError):
            assess(self.source, self.previous, altered, *self.context)


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4):
        raise SystemExit("test_cut.py DAT I_LOG [OUT]")
    EVIDENCE = tuple(map(Path, sys.argv[1:]))
    unittest.main(argv=[sys.argv[0]])
