"""Corpus test and counterexamples for the optional GasLib-39 review."""
from decimal import Decimal
import os
from pathlib import Path
import tempfile
import unittest
from xml.etree import ElementTree as ET

from audit import (
    ATMOSPHERE_PA, DEVICES, NET_SHA, STEM, audit, pressure_pa,
    lower_pressure_effect, read_nomination, zero_gauge_review,
)


class GasLib39(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not (folder := os.environ.get("CORPUS")):
            raise RuntimeError("CORPUS must point to the original GasLib-39 files")
        cls.folder = Path(folder)
        cls.report = audit(cls.folder)

    def test_si_and_unit_precedence(self):
        for attributes, expected in (
            ('value="0" unit="bar"', 0),
            ('value="0" unit="barg"', 101325),
            ('value="0"', 101325),
            ('value="25" unit="bar"', 2500000),
        ):
            self.assertEqual(pressure_pa(ET.fromstring(f"<pressure {attributes} />")), expected)

    def test_all_ten_public_nominations(self):
        self.assertEqual(self.report["node_count"], 39)
        self.assertEqual(self.report["edge_count"], 41)
        self.assertEqual(self.report["nomination_device_pairs_with_unchanged_floor"], 60)
        self.assertEqual(set(self.report["device_bounds"]), DEVICES)
        for row in self.report["device_bounds"].values():
            self.assertEqual(row["zero_gauge_slack_at_minimum_pa"], 2398675)
            self.assertEqual(row["effective_min_with_zero_gauge_pa_abs"], 2500000)
            self.assertEqual(row["largest_redundant_device_min_pa_abs"], 2500000)
        for case in self.report["nominations"].values():
            self.assertEqual(case["fixed_ports"], 7)
            self.assertEqual(case["flow_values_without_explicit_unit"], 7)
            self.assertEqual(case["nomination_pressure_constraints"], 0)
            self.assertLess(abs(Decimal(case["unbalanced_normal_m3_h"])), Decimal("4e-10"))

    def test_effect_when_nodal_floor_is_weaker(self):
        self.assertEqual(lower_pressure_effect(90000, None), 90000)
        self.assertEqual(lower_pressure_effect(90000, 0), 90000)
        self.assertEqual(lower_pressure_effect(90000, ATMOSPHERE_PA), 101325)

    def test_pressures_in_a_nomination_require_reassessment(self):
        raw = b'<root><scenario id="X"><node id="A" type="entry"><flow bound="both" value="0" />' \
              b'<pressure bound="lower" value="2" unit="bar" /></node></scenario></root>'
        with self.assertRaisesRegex(ValueError, "unexpected nomination pressure data"):
            read_nomination(raw, "X", {"A": "entry"})

    def test_review_contract_is_pinned_and_explicit(self):
        review = zero_gauge_review(self.report)
        self.assertEqual(review["schema_version"], "gazflow-gaslib-inlet-pressure-review/v1")
        self.assertEqual(review["net_sha256"], NET_SHA)
        self.assertEqual(review["atmosphere_pa_abs"], 101325)
        self.assertEqual({row["object"] for row in review["decisions"]}, DEVICES)
        for row in review["decisions"]:
            self.assertEqual(row["interpretation"], {"kind": "zero_gauge"})
            self.assertIn("Hypothèse", row["source"])

    def test_modified_topology_is_rejected(self):
        # Both paths exist, so the specific fingerprint guard must fail.
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / f"{STEM}.net").write_text("<network />")
            (folder / f"{STEM}.cs").touch()
            with self.assertRaisesRegex(ValueError, "unexpected topology fingerprint"):
                audit(folder)
