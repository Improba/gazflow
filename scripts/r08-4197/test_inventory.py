"""Regression and envelope checks for the sector 110 drawdown limit."""
from copy import deepcopy
from decimal import Decimal
from pathlib import Path
import sys
import unittest

from inventory import T_K, inventory, papay_bounds, screen_inventory
from islands import kind
from read import value
from structural import audit, load

DAT = None


class Inventory(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if DAT is None:
            raise unittest.SkipTest("supply DAT")
        cls.report = screen_inventory(DAT)
        cls.nodes, cls.links, rates, decisions = load(DAT)
        cuts = audit(cls.nodes, cls.links, rates, decisions)["strict_bypass_conflicts"]
        cls.area = set(cuts["controlValve_110"]["cut"]["nodes"])

    def test_pure_sources_and_monotonicity_guard(self):
        bounds = papay_bounds(self.nodes, 200)
        for e in self.nodes.values():
            if kind(e) != "source":
                continue
            molar_r = 8.31446261815324 * 1000 / value(e, "molarMass", "kg_per_kmol")
            t = T_K / value(e, "pseudocriticalTemperature", "K")
            for p in (1.01325, 7.01325, 16.11325, 70, 101.01325, 200):
                r = p / value(e, "pseudocriticalPressure", "bar")
                z = 1 - 3.52*r/10**(0.9813*t) + 0.274*r*r/10**(0.8157*t)
                density = p*1e5/(molar_r*T_K*z)
                ratio = density/value(e, "normDensity", "kg_per_m_cube")
                self.assertLessEqual(bounds(p, False), ratio)
                self.assertLessEqual(ratio, bounds(p, True))
        with self.assertRaisesRegex(ValueError, "increasing density"):
            papay_bounds(self.nodes, 400)

    def test_volume_and_mesh(self):
        stock = self.report["stock_110"]
        self.assertEqual((stock["pipes"], stock["cells"]), (26, 27))
        self.assertAlmostEqual(stock["volume_m3"], 6125.213287292124)
        self.assertAlmostEqual(stock["initial_ceiling_normal_m3"], 544433.5877810735)
        self.assertAlmostEqual(stock["final_floor_normal_m3"], 5439.54472105997)
        self.assertEqual(stock["available_ceiling_normal_m3"], 538995)

    def test_tighter_node_or_pipe_limit_reduces_bound(self):
        for key in ("sink_929", "pipe_3103"):
            nodes, links = self.nodes.copy(), self.links.copy()
            source = nodes if key in nodes else links
            source[key] = deepcopy(source[key])
            source[key].find("{*}pressureMax").set("value", "10")
            result = inventory(nodes, links, self.area)
            self.assertLess(result["available_ceiling_normal_m3"], 538995)

    def test_independent_failures(self):
        r = self.report
        self.assertEqual(r["counts"], dict(both=1040, only_28=1795, only_110=8, undecided=16))
        self.assertEqual(len(r["undecided"]), 16)
        self.assertTrue(all("cold" in name for name in r["undecided"]))
        self.assertLess(Decimal(r["largest_at_or_below_ceiling"]["demand_normal_m3_24h"]), 105000)
        self.assertGreater(Decimal(r["smallest_over_ceiling"]["demand_normal_m3_24h"]), 859000)
        self.assertEqual(r["c05"]["demand_normal_m3_24h"], "24213.5352")
        self.assertEqual(r["global_physical_feasibility"], "unassessed")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("test_inventory.py DAT")
    DAT = Path(sys.argv[1])
    unittest.main(argv=[sys.argv[0]])
