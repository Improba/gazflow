"""Regression and counterexamples for the GasLib cut certificates."""
from copy import deepcopy
from decimal import Decimal
from pathlib import Path
import sys
import unittest
import xml.etree.ElementTree as ET

from structural import audit, boundary, graph, load, switches, valve_375_cut, witness

DAT = None


class Structural(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if DAT is None:
            raise unittest.SkipTest("supply DAT")
        cls.source = load(DAT)
        cls.result = audit(*cls.source)

    def test_singleton(self):
        _, links, _, _ = self.source
        self.assertEqual(boundary(links, {"sink_178"}), {"controlValve_28"})
        conflict = self.result["strict_bypass_conflicts"]["controlValve_28"]
        self.assertEqual(conflict["group"], "dG_42")
        self.assertFalse(conflict["internal_bypass"] or conflict["external_path"])
        self.assertEqual(conflict["cut"]["closed_boundary"], {})
        self.assertEqual(conflict["cut"]["nodes"], ["sink_178"])
        self.assertEqual(Decimal(conflict["cut"]["sum_normal_m3_h"]), Decimal("855.740463203"))
        self.assertEqual(self.result["global_physical_feasibility"], "unassessed")

    def test_external_path_breaks_cut(self):
        nodes, links, withdrawals, _ = self.source
        other = dict(links, parallel=deepcopy(links["controlValve_28"]))
        other["parallel"].set("id", "parallel")
        self.assertIsNone(witness(nodes, other, withdrawals, graph(other, {}), {}, "controlValve_28"))

    def test_zero_or_reverse_service_breaks_cut(self):
        nodes, links, withdrawals, _ = self.source
        for value in (0, -1):
            changed = dict(withdrawals, sink_178=Decimal(value))
            self.assertIsNone(witness(nodes, links, changed, graph(links, {}), {}, "controlValve_28"))

    def test_not_all_options_force_bypass(self):
        group = ET.fromstring('''<decisionGroup id="g">
            <decision><controlValve id="R" value="1" mode="bypass"/></decision>
            <decision><controlValve id="R" value="1" mode="active"/></decision>
            </decisionGroup>''')
        _, closed, bypass = switches([group])
        self.assertFalse(closed or bypass)


    def test_second_conflict(self):
        conflicts = self.result["strict_bypass_conflicts"]
        self.assertEqual(set(conflicts), {"controlValve_28", "controlValve_110"})
        self.assertEqual(len(self.result["mandatory_forward"]), 40)
        self.assertEqual(conflicts["controlValve_110"]["group"], "dG_43")
        cut = conflicts["controlValve_110"]["cut"]
        self.assertEqual(len(cut["nodes"]), 29)
        self.assertEqual(set(cut["closed_boundary"]), {"valve_413", "valve_421", "valve_422"})
        self.assertEqual(Decimal(cut["sum_normal_m3_h"]), Decimal("1008.8973"))

    def test_gate_and_reverse_capacity(self):
        cut = self.result["valve_375"]
        self.assertEqual(len(cut["nodes"]), 66)
        self.assertEqual(len(cut["zero_sources"]), 4)
        self.assertEqual(len(cut["withdrawals_normal_m3_h"]), 6)
        self.assertEqual(Decimal(cut["sum_normal_m3_h"]), Decimal("36143.737697747"))
        self.assertEqual(Decimal(cut["necessary_density_ratio_if_reverse_allowed"]),
                         Decimal("18071.8688488735"))
        self.assertEqual(set(cut["closed_boundary"]),
                         {"valve_371", "controlValve_23", "controlValve_38", "controlValve_50"})
        self.assertEqual((cut["necessary_flow_from"], cut["necessary_flow_to"]),
                         ("sink_89", "innode_3137"))
        nodes, links, withdrawals, decisions = self.source
        _, closed, _ = switches(decisions)
        with self.assertRaisesRegex(ValueError, "nonzero source"):
            valve_375_cut(nodes, links, dict(withdrawals, source_3=Decimal(-1)), decisions, closed)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("test_structural.py DAT")
    DAT = Path(sys.argv[1])
    unittest.main(argv=[sys.argv[0]])
