"""Cross-check decimal geometry and the unmodified local E08 decision function."""
import importlib.util
import json
import os
from pathlib import Path
import sys
import unittest

from diagnostic import Box, D, audit, inversion, read


def module(path):
    spec = importlib.util.spec_from_file_location("e08_read_only", path)
    result = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = result
    spec.loader.exec_module(result)
    return result


class Verification(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = Path(os.environ["E08_SOURCE"])
        docs = source / "docs/science/validation/hydrates-e08"
        cls.published = json.loads((docs / "comparison.json").read_text())
        cls.example = json.loads((docs / "cases.json").read_text())["01_cold"]
        cls.data = read(Path(os.environ["E08_CACHE"]))
        cls.metrics = audit(cls.data)
        cls.eq = module(source / "scripts/hydrates-e08/equilibrium.py")
        points = tuple(cls.eq.Point(x.row, float(1000*x.p), float(1000*x.dp), float(x.t), float(x.dt))
                       for x in cls.data[569][:15])
        cls.model = cls.eq.Model(points, tuple(tuple(interval) for interval in
                                cls.published["excluded_pressure_bands_pa_abs"]))

    def observe(self, p, dp, **changes):
        row = dict(self.example, pressure_pa_abs=p, dew_pressure_pa_abs=p, pressure_uncertainty_pa=dp)
        return self.eq.diagnose({**row, **changes}, self.model)

    def test_exact_disjoint_pairs_and_held_out_coverage(self):
        self.assertEqual(self.metrics["source_sha256"], self.published["source_sha256"])
        self.assertEqual(self.metrics["covered_count"], 18)
        self.assertEqual(self.metrics["covered_and_unmasked_count"], 15)
        self.assertEqual(self.metrics["covered_rows_touching_masks"], ["446:2", "446:4", "1006:10"])
        self.assertEqual(self.metrics["unmasked_rows_above_dew_limit"], ["446:7"])
        events = self.metrics["conflicts"]
        self.assertEqual([x["pressure_window_pa_abs"] for x in events],
                         self.published["excluded_pressure_bands_pa_abs"])
        self.assertEqual([x["sample"] for x in events], ["446:2", "446:4"])
        self.assertEqual([(x["inversions"][0]["gap_kpa"], x["inversions"][0]["opposite_gap_k"])
                          for x in events], [("92", "0.225"), ("4", "0.055")])
        self.assertEqual([x["same_coordinates_in_477"][0]["opposite_gap_k"] for x in events],
                         ["0.18", "0.01"])

    def test_touching_boxes_do_not_establish_a_strict_inversion(self):
        a = Box(1, 1, D(10), D(1), D(20), D(1))
        self.assertIsNone(inversion(a, Box(2, 1, D(12), D(1), D(17), D(1))))
        self.assertIsNone(inversion(a, Box(2, 1, D(13), D(1), D(18), D(1))))
        self.assertIsNotNone(inversion(a, Box(2, 1, D(13), D(1), D(17), D(1))))

    def test_each_mask_includes_contacts_from_both_sides(self):
        for lo, hi in self.model.conflicts:
            for border, sign in ((lo, -1), (hi, 1)):
                with self.subTest(border=border):
                    result = self.observe(border + sign * 1000, 1000)
                    self.assertEqual(result["reason"], "conflicting_reference")
                    self.assertEqual(result["free_water"], "indeterminate")
                    self.assertEqual(result["hydrate"], "indeterminate")
                    outside = self.observe(border + sign * 1001, 1000)
                    self.assertNotEqual(outside.get("reason"), "conflicting_reference")

    def test_upper_reachability_cut_at_7424_kpa(self):
        dew = dict(water_dew_point_k=283.8, dew_point_uncertainty_k=0.1)
        at = self.observe(7_423_000, 1000, **dew)
        beyond = self.observe(7_423_001, 1000, **dew)
        self.assertEqual(at["hydrate"], "possible")
        self.assertEqual(beyond["reason"], "liquid_dew_point_not_separated_from_hydrate")
        self.assertGreater(beyond["equilibrium_bracket_k"][1], self.model.points[-1].t)

    def test_low_pressure_side_of_the_first_reference_row(self):
        state = dict(temperature_k=273.6, temperature_uncertainty_k=0.05)
        at = self.observe(2_968_000, 1000, **state)
        before = self.observe(2_967_999, 1000, **state)
        self.assertEqual(at["hydrate"], "possible")
        self.assertEqual(before["hydrate"], "indeterminate")
        self.assertEqual(before["free_water"], "condensation_possible")
        self.assertLess(before["equilibrium_bracket_k"][0], self.model.points[0].t)

    def test_bad_units_composition_or_dew_reference(self):
        for p, extra, reason in [
            (5500, {}, "outside_pressure_range"),
            (5_500_000, {"temperature_k": 5.85}, "outside_temperature_range"),
            (5_500_000, {"dry_mole_fractions": {"CH4": 0.99, "CO2": 0.01}}, "unsupported_composition"),
            (5_500_000, {"aqueous_phase": "brine"}, "unsupported_composition"),
            (5_500_000, {"dew_pressure_pa_abs": 101325}, "invalid_uncertainty_or_dew_pressure"),
        ]:
            with self.subTest(reason=reason):
                result = self.observe(p, 1000, **extra)
                self.assertEqual(result["reason"], reason)
                self.assertEqual((result["free_water"], result["hydrate"]),
                                 ("indeterminate", "indeterminate"))


if __name__ == "__main__":
    unittest.main()
