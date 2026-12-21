from dataclasses import replace
from itertools import product
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import os
import unittest

from confrontation import HERE, Measurement, archives, e08, evaluate, interpolate, residual, run


CACHE = os.environ.get("E08_CACHE")


def state(p, up, t, ut):
    return {
        "dry_mole_fractions": {"CH4": 1.0}, "aqueous_phase": "pure_water",
        "pressure_pa_abs": p, "pressure_uncertainty_pa": up,
        "temperature_k": t, "temperature_uncertainty_k": ut,
        "water_dew_point_k": 283.8, "dew_point_uncertainty_k": 0.05,
        "dew_pressure_pa_abs": p, "humidity_source": "synthetic software check",
    }


class NumericalChecks(unittest.TestCase):
    def test_sensitivity_across_a_knot(self):
        points = (Measurement(1, 0, 1, 20, 1), Measurement(2, 10, 1, 30, 1),
                  Measurement(3, 25, 1, 40, 1))
        sample = Measurement(1, 10, 2, 30, 1)
        for axes in (("p", "up", "t", "ut"), ("t", "ut", "p", "up")):
            x, ux, y, uy = axes
            values = []
            for signs in product((-1, 1), repeat=8):
                curve = [(getattr(pt, x) + signs[2 * i] * getattr(pt, ux),
                          getattr(pt, y) + signs[2 * i + 1] * getattr(pt, uy))
                         for i, pt in enumerate(points)]
                value = interpolate(curve, getattr(sample, x) + signs[6] * getattr(sample, ux))
                values.append(value - getattr(sample, y) - signs[7] * getattr(sample, uy))
            result = residual(points, sample, axes)
            self.assertEqual(result["nominal"], 0)
            self.assertEqual(result["interval"], [min(values), max(values)])

    def test_no_linear_extension_and_distinguish_partial_encadrement(self):
        points = (e08.Point(1, 100, 1, 270, 0.1), e08.Point(2, 150, 1, 280, 0.1))
        refs = tuple(map(Measurement.from_point, points))
        model = e08.Model(points, ())
        nominal = evaluate(model, refs, e08.Point(1, 102, 3, 275, 0.2))
        self.assertEqual(nominal["scope"], "pressure_interval_not_bracketed")
        self.assertIsNotNone(nominal["temperature_residual_k"]["nominal"])
        self.assertIsNone(nominal["temperature_residual_k"]["interval"])
        outside = evaluate(model, refs, e08.Point(1, 160, 1, 281, 0.2))
        self.assertEqual(outside["scope"], "outside_nominal_pressure")
        for direction in ("temperature_residual_k", "pressure_residual_pa"):
            self.assertTrue(all(v is None for v in outside[direction].values()))

    def test_inversion_ignores_contact_preserves_direction_and_distance(self):
        points = (e08.Point(1, 100, 1, 270, 0.1), e08.Point(2, 150, 1, 280, 0.1))
        refs = tuple(map(Measurement.from_point, points))
        model = e08.Model(points, ())
        witness = e08.Point(1, 148, 1, 281, 0.2)
        self.assertEqual(evaluate(model, refs, witness)["resolved_inversions"], [])
        result = evaluate(model, refs, replace(witness, p=147))
        inversion, = result["resolved_inversions"]
        self.assertEqual(inversion["support_row"], 2)
        self.assertTrue(inversion["witness_at_lower_pressure"])
        self.assertEqual(float(inversion["temperature_gap_k"]), 0.7)
        self.assertEqual(inversion["pressure_gap_pa"], 1)


@unittest.skipUnless(CACHE, "E08_CACHE is required for archived experiments")
class FrozenCampaignChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cache = Path(CACHE)
        cls.model, cls.reference, _ = archives(cls.cache)

    def test_report_and_unchanged_reference(self):
        observed = json.loads(json.dumps(run(self.cache), default=float))
        self.assertEqual(observed, json.loads((HERE / "resultats.json").read_text()))
        self.assertEqual(self.reference, json.loads((HERE.parent / "comparison.json").read_text()))
        self.assertEqual(sum(len(s["published"]["rows"]) for s in observed["witnesses"].values()), 37)

    def test_reject_out_of_scope_pressure_and_humidity(self):
        qualified = state(4_500_000, 100_000, 277.6, 0.1)
        absent_humidity = dict(qualified)
        del absent_humidity["water_dew_point_k"]
        cases = [
            (state(4_200_000, 100_000, 277.9, 0.1), "conflicting_reference"),
            (state(6_400_000, 100_000, 281.9, 0.1), "conflicting_reference"),
            (state(8_300_000, 100_000, 283.0, 0.1), "outside_pressure_range"),
            (state(2_900_000, 200_000, 274.2, 0.1), "outside_pressure_range"),
            (absent_humidity, "missing_humidity"),
            (dict(qualified, water_dew_point_k=10.65), "outside_temperature_range"),
            (dict(qualified, water_dew_point_k=278.0), "liquid_dew_point_not_separated_from_hydrate"),
            (dict(qualified, dew_pressure_pa_abs=101_325), "invalid_uncertainty_or_dew_pressure"),
        ]
        for row, reason in cases:
            with self.subTest(reason=reason, row=row):
                result = e08.diagnose(row, self.model)
                self.assertEqual(result["hydrate"], "indeterminate")
                self.assertEqual(result["free_water"], "indeterminate")
                self.assertEqual(result["reason"], reason)

    def test_experimental_mixture_and_brine_require_refusal(self):
        # Maekawa table 1, 97.9 vol% CH4 in pure water. Table 2, 3 wt% salt.
        mixture = state(3_200_000, 100_000, 277.0, 0.1)
        brine = state(4_500_000, 100_000, 277.6, 0.1)
        self.assertEqual(e08.diagnose(mixture, self.model)["hydrate"], "above_boundary")
        self.assertEqual(e08.diagnose(brine, self.model)["hydrate"], "possible")
        mixture["dry_mole_fractions"] = {"CH4": 0.979, "C2H6": 0.021}
        brine["aqueous_phase"] = "water_nacl_3_wt_percent"
        seawater = state(3_450_000, 70_000, 275.0, 0.2)
        self.assertEqual(e08.diagnose(seawater, self.model)["reason"], "hydrate_boundary_overlap")
        seawater["aqueous_phase"] = "filtered_seawater_33_5_per_mille"
        for row in (mixture, brine, seawater):
            with self.subTest(row=row):
                self.assertEqual(e08.diagnose(row, self.model), {
                    "hydrate": "indeterminate", "free_water": "indeterminate",
                    "reason": "unsupported_composition",
                })

    def test_archive_integrity(self):
        with TemporaryDirectory() as temporary:
            cache = Path(temporary)
            with self.assertRaises(FileNotFoundError):
                run(cache)
            (cache / "dataset_jsons.json").write_text("[]")
            with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
                run(cache)


if __name__ == "__main__":
    unittest.main()
