"""Contrôles indépendants des cibles E05, sans moteur GazFlow."""
import csv
import json
from pathlib import Path
import unittest

from reference import reference, recovered_pa, downstream


def frozen():
    return json.loads(Path(__file__).with_name("expected.json").read_text())


class Reference(unittest.TestCase):
    def test_frozen_targets(self):
        self.assertEqual(frozen(), reference())

    def test_detect_millibar_misreported_as_pascal(self):
        corrupted = frozen()
        corrupted["column"]["top_pa_gauge"] /= 100
        with self.assertRaises(AssertionError):
            self.assertEqual(corrupted, reference())

    def test_static_pressure_needs_local_air(self):
        values = reference()["column"]
        with Path(__file__).with_name("krakow.csv").open(newline="") as stream:
            source, top = csv.DictReader(stream)
        self.assertEqual((source["node"], top["node"]), ("C", "A"))
        self.assertEqual(float(top["elevation_m"]) - float(source["elevation_m"]), 38)
        self.assertEqual(recovered_pa(source["pressure_kpa"], top["pressure_kpa"]), 188)
        self.assertLess(values["gas_pa_abs"][-1], 103925)
        self.assertGreater(values["top_pa_gauge"], 2600)
        self.assertLess(values["gas_pa_abs"][-1] - 101325, 2600)

    def test_unequal_diameters_do_not_split_evenly(self):
        mesh = reference()["mesh"]
        self.assertAlmostEqual(sum(mesh["flow_kg_s"]), 0.016)
        self.assertGreater(mesh["flow_kg_s"][1], 0.008)
        self.assertLess(mesh["flow_kg_s"][0], 0.008)

    def test_growth_requires_larger_diameters(self):
        rows = reference()["diameters"]
        self.assertEqual([row["smallest_mm"] for row in rows], [63, 75, 90])
        for row in rows:
            self.assertEqual(row["out_pa_abs"], sorted(row["out_pa_abs"]))

    def test_no_fictitious_pressure_or_size(self):
        for pressure, diameter in [(0, 75), (103925, 0), (2600, 63)]:
            with self.assertRaises(ValueError):
                downstream(pressure, 300, diameter, 16)

    def test_cascade_loses_control_at_high_flow(self):
        low, high = reference()["cascade"]
        self.assertEqual(low["out_pa_abs"], 103400)
        self.assertLess(high["out_pa_abs"], 103400)
        self.assertEqual(high["inlet2_pa_abs"], high["out_pa_abs"])


if __name__ == "__main__":
    unittest.main()
