"""Static nominal cuts and synthetically perturbed gauges. No hydraulic solve."""
from pathlib import Path
import sys
import unittest

from read import corpus
from islands import candidates, verify_islands

DATA = Path(__file__).resolve().parents[2] / "back/dat"


class Islands(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if __name__ != "__main__" and not (DATA/"GasLib-4197.net").is_file():
            raise unittest.SkipTest("external corpus")
        cls.source = corpus(DATA)
        cls.zones = candidates(*cls.source)

    def setUp(self):
        nodes, links, _ = self.source
        self.p = dict.fromkeys(nodes, 6000000.)
        self.gauges = dict.fromkeys(self.zones, 6000000.)
        self.flows = dict.fromkeys(links, 0.)
        self.inj = dict.fromkeys(nodes, 0.)
        self.modes = {k:dict(element="regulator",mode="automatic_closed")
                      for k,e in links.items() if e.tag.endswith("}controlValve")}

    def run_check(self):
        return verify_islands(*self.source, self.p, self.flows, self.inj, self.modes,
                              self.gauges, 1e-12)

    def test_components(self):
        self.assertEqual(len(self.zones),8)
        self.assertEqual(sum(len(x[0]) for x in self.zones.values()),36)
        self.assertEqual(len(self.run_check()),8)

    def test_unexpected_and_missing_reference(self):
        for wrong in ("innode_3202", "source_11", "sink_344", "unknown"):
            self.gauges[wrong] = 6000000.
            with self.assertRaises(ValueError):
                self.run_check()
            del self.gauges[wrong]
        del self.gauges["innode_3204"]
        with self.assertRaises(ValueError):
            self.run_check()

    def test_pressures_and_flow(self):
        for table, key, bad in [(self.gauges,"innode_3204",6000001.1),
                                (self.inj,"sink_344",1e-3),
                                (self.flows,"pipe_1218",1e-3),
                                (self.flows,"controlValve_59",1e-3)]:
            old, table[key] = table[key], bad
            with self.assertRaises(ValueError):
                self.run_check()
            table[key] = old

    def test_throughflow_is_not_an_island(self):
        self.p["innode_3141"] = self.p["sink_1003"]-150000
        self.p["innode_3139"] = self.p["innode_3138"]+150000
        for key in ("controlValve_81", "controlValve_83"):
            self.flows[key] = .02
            self.modes[key]["mode"] = {"pressure":"wide_open"}
        self.flows["pipe_2099"] = .02
        with self.assertRaises(ValueError):
            self.run_check()
        del self.gauges["innode_3139"]
        self.assertTrue(any(r["transit"] for r in self.run_check()))

    def test_boundary_equality_does_not_float(self):
        self.p["innode_3204"] -= 150000
        self.gauges["innode_3204"] -= 150000
        self.modes["controlValve_117"]["mode"] = {"closing_boundary":"wide_open"}
        with self.assertRaises(ValueError):
            self.run_check()
        del self.gauges["innode_3204"]
        self.run_check()


if __name__ == "__main__":
    DATA = Path(sys.argv.pop(1))
    unittest.main()
