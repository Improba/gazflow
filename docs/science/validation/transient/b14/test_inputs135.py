"""Contrôles du rapprochement des retraits, hors corpus téléchargé."""
import math
import unittest
from xml.etree import ElementTree as ET

from inputs135 import audit_demands, public_flows


def nomination():
    tree = ET.Element("scenario")
    for kind, prefix, count, value in (("entry", "source", 6, 660), ("exit", "sink", 99, 40)):
        for i in range(1, count + 1):
            node = ET.SubElement(tree, "node", type=kind, id=f"{prefix}_{i}")
            ET.SubElement(node, "flow", value=str(value), bound="both", unit="1000m_cube_per_hour")
    return tree


def study():
    q = -345.4 / 99
    initial = {f"sink_{i}": q for i in range(1, 100)}
    profiles = {key: {"interpolation": "linear", "points": [
        {"time_s": 3600*h, "value": q * (1 + math.sin(math.pi * h / 12) / 100)}
        for h in range(25)]} for key in initial}
    return {"size": 135, "variant": "nominal", "conditions": {"mass_injection_kg_s": initial},
            "boundary_profiles": {"mass_injection_kg_s": profiles}}


class TestDemands(unittest.TestCase):
    def setUp(self):
        self.raw = nomination()
        self.base = public_flows(self.raw)

    def test_calendar_and_units(self):
        self.assertAlmostEqual(sum(self.base.values()), 863.5)
        self.assertAlmostEqual(audit_demands(study(), self.base)["total_kg"], 29842560.)

    def test_units_and_identity_not_inferred(self):
        self.raw[0][0].set("unit", "m_cube_per_hour")
        with self.assertRaises(ValueError):
            public_flows(self.raw)
        clone = nomination()
        clone[-1].set("id", "sink_1")
        with self.assertRaises(ValueError):
            public_flows(clone)

    def test_variants_and_missing_samples(self):
        case = study()
        case["variant"] = "peak"
        with self.assertRaises(ValueError):
            audit_demands(case, self.base)
        case["variant"] = "nominal"
        points = case["boundary_profiles"]["mass_injection_kg_s"]["sink_9"]["points"]
        points[-1]["time_s"] = 82800
        with self.assertRaises(ValueError):
            audit_demands(case, self.base)

    def test_shift_between_neighbours_preserves_network_total(self):
        case = study()
        flows = case["boundary_profiles"]["mass_injection_kg_s"]
        flows["sink_1"]["points"][6]["value"] -= .01
        flows["sink_2"]["points"][6]["value"] += .01
        with self.assertRaisesRegex(ValueError, "sink_1"):
            audit_demands(case, self.base)

    def test_mixed_units_and_nonfinite_observations(self):
        for faulty in [-.003488888888889, True, float("nan"), -float("inf")]:
            case = study()
            case["conditions"]["mass_injection_kg_s"]["sink_71"] = faulty
            with self.assertRaises(ValueError):
                audit_demands(case, self.base)
