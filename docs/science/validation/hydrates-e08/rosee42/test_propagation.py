"""Contrôles des fenêtres de température et rejeu optionnel sur archives."""
from dataclasses import replace
import json
import os
from pathlib import Path
import unittest

from propagation import (HERE, LOCAL_UT, SAMPLES, diagnosis, e08, methane, mixtures,
                         partition, rounded, run)


class SyntheticTests(unittest.TestCase):
    def setUp(self):
        points = tuple(e08.Point(i, p * 1e6, 1000, t, 0.1)
                       for i, (p, t) in enumerate(((3, 274), (4, 277), (5, 278), (7, 284)), 1))
        self.model = e08.Model(points, ())

    def test_open_gap_and_contacts(self):
        # D_ref = [282.93, 283.07], D_sub = [279.80, 280.20], u_local = 0.1
        result = partition(self.model, SAMPLES[0], 280.0, 0.2)
        self.assertAlmostEqual(result["opposite_water_width_k"], 282.83 - 280.30)
        self.assertEqual(result["lost_hydrate_possible_width_k"], 0)
        for t, dew, ud in [(280.30, 280.0, 0.2), (282.83, 283.0, 0.07)]:
            check = diagnosis(self.model, 4_374_000, 1500, t, dew, ud)
            self.assertEqual(check["reason"], "dew_point_overlap")

    def test_touching_hydrate_gives_no_opposite_statement(self):
        # H = [276.9, 278.1], D_sub begins at 278.1 K
        result = partition(self.model, SAMPLES[0], 278.2, 0.1)
        self.assertEqual(result["opposite_water_width_k"], 0)
        self.assertAlmostEqual(result["lost_hydrate_possible_width_k"], 276.8 - 274.1)
        for row in result["segments"]:
            self.assertEqual(row["substitution"]["reason"],
                             "liquid_dew_point_not_separated_from_hydrate")

    def test_pressure_contact_prevents_scoring(self):
        excluded = e08.Model(self.model.points, ((4e6, 4_372_500),))
        with self.assertRaisesRegex(ValueError, "conflicting_reference"):
            methane(excluded, None, SAMPLES[0])

    def test_incomplete_sensitivity_is_not_reduced_to_available_values(self):
        def partial_solver(p, ppm):
            return 280.0 if p == 4_374_000 else None

        row = methane(self.model, partial_solver, SAMPLES[0])
        self.assertFalse(row["complete"])
        self.assertEqual(len(row["scenarios"]), 9)
        self.assertEqual(sum(r["calculated_k"] is None for r in row["scenarios"]), 6)
        self.assertNotIn("expanded", row)
        self.assertIsNone(row["matching_ppm_mol"])

    def test_no_extrapolation(self):
        with self.assertRaisesRegex(ValueError, "hors encadrement"):
            methane(self.model, None, replace(SAMPLES[0], pressure_pa_abs=2_990_000))


@unittest.skipUnless(os.environ.get("E08_CACHE"), "E08_CACHE requis")
class ArchiveTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cache = Path(os.environ["E08_CACHE"])
        cls.model, _ = e08.load(cache)
        cls.report = run(cache)

    def test_comparison_replays(self):
        self.assertEqual(rounded(self.report), json.loads((HERE / "resultats.json").read_text()))
        self.assertEqual(self.model.conflicts, ((3_992_000, 4_354_000), (5_994_000, 6_434_000)))

    def test_water_inversion_and_calculated_pressure_spans(self):
        from rosee import LiquidDew, content
        dew = LiquidDew()
        for row, sample in zip(self.report["methane"], SAMPLES, strict=True):
            self.assertTrue(row["complete"])
            self.assertEqual(len(row["scenarios"]), 9)
            self.assertLess(row["scenario_span_k"][1], sample.temperature_k - sample.temperature_halfwidth_k)
            ppm = row["matching_ppm_mol"]
            check = dew.temperature(sample.pressure_pa_abs, content(ppm / 1e6))
            self.assertAlmostEqual(check, sample.temperature_k, places=6)
            self.assertGreater(ppm, 1.10 * sample.water_ppm_mol)

    def test_substitution_at_fixed_temperatures(self):
        first, second = self.report["methane"]
        self.assertAlmostEqual(first["residual_k"], -3.081114, places=6)
        self.assertAlmostEqual(second["residual_k"], -4.029991, places=6)
        self.assertAlmostEqual(first["same_halfwidth"]["opposite_water_width_k"], 2.741114, places=6)
        self.assertAlmostEqual(first["expanded"]["lost_hydrate_possible_width_k"], 4.54)
        self.assertAlmostEqual(second["same_halfwidth"]["lost_hydrate_possible_width_k"], 8.36)
        for row, sample, t, key, initial, changed in (
            (first, SAMPLES[0], 281, "free_water", "condensation_possible", "above_dew_point"),
            (second, SAMPLES[1], 281, "hydrate", "possible", "indeterminate"),
        ):
            base = (self.model, sample.pressure_pa_abs, sample.pressure_halfwidth_pa, t)
            u = sample.temperature_halfwidth_k
            self.assertEqual(diagnosis(*base, sample.temperature_k, u)[key], initial)
            self.assertEqual(diagnosis(*base, row["nominal_k"], u)[key], changed)

    def test_intervals_cover_domain_and_match_direct_sampling(self):
        for row, sample in zip(self.report["methane"], SAMPLES, strict=True):
            for case in ("same_halfwidth", "expanded"):
                test = row[case]
                start = self.model.points[0].t + LOCAL_UT
                for segment in test["segments"]:
                    left, right = segment["open_interval_k"]
                    self.assertEqual(left, start)
                    self.assertGreater(right, left)
                    start = right
                    for fraction in (0.01, 0.99):
                        args = (self.model, sample.pressure_pa_abs, sample.pressure_halfwidth_pa,
                                left + fraction * (right - left))
                        ref = diagnosis(*args, sample.temperature_k, sample.temperature_halfwidth_k)
                        alt = diagnosis(*args, row["nominal_k"], test["substitution_halfwidth_k"])
                        self.assertEqual(ref, segment["reference"])
                        self.assertEqual(alt, segment["substitution"])
                self.assertEqual(start, self.model.points[-1].t - LOCAL_UT)

    def test_additional_mixtures_at_5mpa(self):
        # Post hoc, Haghighi (2009), tables 5.4 to 5.6. Hold water dew point fixed.
        blends = (
            {"CH4": 0.86, "C2H6": 0.05, "C3H8": 0.06, "nC4H10": 0.03},
            {"CH4": 0.94, "C2H6": 0.02, "C3H8": 0.015, "N2": 0.02, "CO2": 0.005},
        )
        for up in (30_000, 100_000):
            state = (self.model, 5_000_000, up, 283.15, 283.70, 0.10)
            band = e08.bracket(self.model.points, 5_000_000, up)
            self.assertAlmostEqual(283.15 - LOCAL_UT - band.high_k, 2.87)
            self.assertEqual(diagnosis(*state)["hydrate"], "above_boundary")
            for blend in blends:
                self.assertAlmostEqual(sum(blend.values()), 1)
                self.assertEqual(diagnosis(*state, blend)["reason"], "unsupported_composition")

    def test_all_mixture_rows_rejected(self):
        raw = mixtures(self.model)
        self.assertAlmostEqual(sum(raw["dry_mole_fractions"].values()), 1)
        self.assertEqual(len(raw["rows"]), 7)
        for row in raw["rows"]:
            self.assertEqual(row["as_reported_composition"], {
                "free_water": "indeterminate", "hydrate": "indeterminate",
                "reason": "unsupported_composition"})
        covered = [r for r in raw["rows"] if "methane_bracket_k" in r]
        self.assertEqual([r["water_ppmv"] for r in covered], [404, 287, 217])
        self.assertTrue(all(r["observed_condensed_phase"] == "hydrate" for r in covered))
        self.assertEqual([r["forced_pure_methane"]["hydrate"] for r in covered],
                         ["above_boundary", "above_boundary", "indeterminate"])
        self.assertEqual(covered[-1]["forced_pure_methane"]["reason"], "hydrate_boundary_overlap")


if __name__ == "__main__":
    unittest.main()
