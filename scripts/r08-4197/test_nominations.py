"""Corpus coverage and counterexamples for the three GasLib-4197 cut screens."""
from decimal import Decimal
from pathlib import Path
import sys
import unittest

from nominations import BYPASSES, GATE, screen, unopposed_demand, withdrawals

DAT = None


class SignTests(unittest.TestCase):
    def setUp(self):
        self.xml = """<boundaryValue xmlns="http://gaslib.zib.de/Gas"><scenario>
          <node id="a" type="entry"><flow bound="both" unit="1000m_cube_per_hour" value="0"/></node>
          <node id="b" type="exit"><flow bound="both" unit="1000m_cube_per_hour" value="0.123"/></node>
          </scenario></boundaryValue>"""
        self.expected = {"a": "entry", "b": "exit"}

    def test_service_sign_and_unit(self):
        values = withdrawals(self.xml, self.expected)
        self.assertEqual(unopposed_demand(values, self.expected), Decimal(123))
        self.assertEqual(unopposed_demand(values, ["a"]), 0)

    def test_injection_cancels_certificate_even_with_positive_volume_balance(self):
        values = withdrawals(self.xml.replace('value="0"', 'value="0.001"'), self.expected)
        self.assertGreater(sum(values.values()), 0)
        self.assertIsNone(unopposed_demand(values, self.expected))
        reversed_exit = withdrawals(self.xml.replace("0.123", "-0.123"), self.expected)
        self.assertIsNone(unopposed_demand(reversed_exit, ["b"]))

    def test_invalid_inputs(self):
        for old, new in (("1000m_cube_per_hour", "kg_per_s"), ("both", "lower"),
                         ("0.123", "NaN"), ("exit", "entry"), ('id="b"', 'id="a"')):
            with self.subTest(old=old), self.assertRaises(ValueError):
                withdrawals(self.xml.replace(old, new), self.expected)
        with self.assertRaisesRegex(ValueError, "missing service"):
            withdrawals(self.xml, dict(self.expected, c="exit"))


class CorpusTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if DAT is None:
            raise unittest.SkipTest("supply DAT")
        cls.report = screen(DAT)

    def test_no_candidate_and_positive_floor(self):
        r = self.report
        first, second = BYPASSES
        self.assertEqual(r["services"][first], ["sink_178"])
        self.assertEqual(r["services"][second], ["sink_10", "sink_929", "sink_930", "sink_931"])
        self.assertEqual(r["counts"], {"total": 2859, first: 2835, second: 2859, GATE: 1165})
        self.assertEqual(r["minimum_positive_normal_m3_h"][second],
                         {"value": "303.551401443", "nomination": "nomination_warm_0327.scn"})
        self.assertEqual(len(r["zero_sink_178"]), 24)
        self.assertEqual(r["not_excluded_by_bypass_cuts"], [])
        self.assertEqual(r["global_physical_feasibility"], "unassessed")

    def test_375_includes_dormant_services(self):
        # The reference case has six nonzero withdrawals, but the cut has 21 services.
        services = self.report["services"][GATE]
        self.assertEqual(len(services), 21)
        self.assertTrue({"source_3", "source_4", "source_5", "source_8"} <= set(services))
        self.assertEqual({k: row[GATE] for k, row in self.report["by_band"].items()},
                         {"cold": 0, "cool": 29, "hot": 436, "mild": 53, "warm": 647})


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("test_nominations.py DAT")
    DAT = Path(sys.argv[1])
    unittest.main(argv=[sys.argv[0]])
