"""E08 counterexamples, analytic witnesses and optional pinned NIST check."""
import json
from pathlib import Path
import tempfile
import unittest

import equilibrium as eq


def state(**changes):
    return {
        "dry_mole_fractions": {"CH4": 1.0}, "aqueous_phase": "pure_water",
        "pressure_pa_abs": 5_500_000, "pressure_uncertainty_pa": 10_000,
        "temperature_k": 279, "temperature_uncertainty_k": 0.1,
        "water_dew_point_k": 283, "dew_point_uncertainty_k": 0.1,
        "dew_pressure_pa_abs": 5_500_000, "humidity_source": "synthetic",
        **changes,
    }


class Diagnostic(unittest.TestCase):
    def setUp(self):
        # Linear arithmetic witness only. These rows certify no real substance.
        self.points = tuple(eq.Point(i, i * 1e6, 1000, 270 + 2 * i, 0.01)
                            for i in range(2, 9))
        self.model = eq.Model(self.points, ())

    def test_interpolation_and_uncertainty_use_distinct_brackets(self):
        mid = eq.bracket(self.points, 5_500_000, 10_000)
        self.assertEqual(mid.interpolated_k, 281)
        self.assertEqual((mid.low_k, mid.high_k), (279.99, 282.01))
        knot = eq.bracket(self.points, 5_000_000, 0)
        self.assertEqual((knot.left.index, knot.right.index), (4, 6))
        self.assertIsNone(eq.bracket(self.points, 2_001_000, 1))
        self.assertIsNone(eq.bracket(self.points, 7_999_000, 1))

    def test_missing_or_unqualified_input_is_indeterminate(self):
        for key in state():
            row = state()
            del row[key]
            with self.subTest(key=key):
                self.assertEqual(eq.diagnose(row, self.model)["hydrate"], "indeterminate")
        for bad in [
            {"aqueous_phase": "seawater"}, {"dry_mole_fractions": {"CH4": True}},
            {"dry_mole_fractions": {"CH4": 0.99, "H2": 0.01}}, {"temperature_k": 265},
            {"pressure_uncertainty_pa": -1}, {"pressure_pa_abs": 5.5},
            {"dew_pressure_pa_abs": 101325}, {"water_dew_point_k": float("nan")},
            {"temperature_uncertainty_k": float("inf")}, {"humidity_source": " "},
            {"salt_molality": 1}, {"temperature_k": 285.99},
        ]:
            with self.subTest(bad=bad):
                result = eq.diagnose(state(**bad), self.model)
                self.assertEqual(result["hydrate"], "indeterminate")
                self.assertEqual(result["free_water"], "indeterminate")

    def test_humidity_is_not_a_hydrate_detection(self):
        risk = eq.diagnose(state(), self.model)
        self.assertEqual((risk["free_water"], risk["hydrate"]),
                         ("condensation_possible", "possible"))
        crossed = eq.diagnose(state(temperature_k=281), self.model)
        self.assertEqual(crossed["free_water"], "condensation_possible")
        self.assertEqual(crossed["hydrate"], "indeterminate")
        dry = eq.diagnose(state(temperature_k=285), self.model)
        self.assertEqual((dry["free_water"], dry["hydrate"]),
                         ("above_dew_point", "above_boundary"))
        # Touching either bound is not strict separation.
        overlap = eq.diagnose(state(temperature_k=283), self.model)
        self.assertEqual(overlap["free_water"], "indeterminate")
        self.assertEqual(eq.diagnose(state(water_dew_point_k=281), self.model)["hydrate"],
                         "indeterminate")

    def test_disagreeing_experiment_blocks_classification(self):
        witness = eq.Point(19, 5_600_000, 1000, 282.8, 0.1)
        statistics, conflicts = eq.compare(self.points, [witness])
        self.assertEqual(statistics["incompatible_rows"], [19])
        self.assertEqual(eq.diagnose(state(), eq.Model(self.points, conflicts))["reason"],
                         "conflicting_reference")

    def test_wrong_phase_or_component_is_not_a_boundary(self):
        data = {"dsetid": 569, "refid": 167,
                "GHSample": [{"cid": 4, "preferred_name": "water"},
                             {"cid": 15, "preferred_name": "methane"}],
                "GHPhaseList": ["GH", "A", "G"], "GHTP": [{
                    "temperature": 280, "pressure": 5000, "temp_uncert": 0.1,
                    "press_uncert": 10, "GHProp": None, "GHComposition": []
                }]}
        point, = eq.extract(data, 167, 1)
        self.assertEqual((point.p, point.up), (5_000_000, 10_000))
        for bad in [dict(data, GHPhaseList=["GH", "A"]), dict(data, GHSample=[]),
                    dict(data, GHTP=[dict(data["GHTP"][0], temp_uncert=None)]),
                    dict(data, GHTP=[dict(data["GHTP"][0], GHProp={"molality": 1})])]:
            with self.assertRaises(ValueError):
                eq.extract(bad, 167, 1)

    def test_no_corpus_or_broken_seal_is_not_a_valid_model(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).parent) as tmp:
            with self.assertRaises(OSError):
                eq.load(Path(tmp))
            (Path(tmp) / "dataset_jsons.json").write_text("[]")
            with self.assertRaises(ValueError):
                eq.load(Path(tmp))
        self.assertEqual(eq.diagnose(state(), None)["hydrate"], "indeterminate")

    @unittest.skipUnless((eq.CACHE / "dataset_jsons.json").exists(), "run --fetch for SRD 156")
    def test_pinned_measurements_and_independent_witnesses(self):
        model, summary = eq.load(eq.CACHE)
        self.assertEqual(len(model.points), 15)
        self.assertEqual(summary["comparisons"]["446"]["incompatible_rows"], [2, 4])
        self.assertEqual(summary["comparisons"]["1006"]["compared"], 11)
        self.assertEqual(eq.diagnose(state(), model)["hydrate"], "possible")
        self.assertEqual(eq.diagnose(state(pressure_pa_abs=4_190_000, dew_pressure_pa_abs=4_190_000),
                                     model)["reason"], "conflicting_reference")
        self.assertEqual(summary, json.loads((eq.DOCS / "comparison.json").read_text()))

    def test_rounding_at_boundary_is_not_evidence(self):
        points = list(self.points)
        points[3] = eq.Point(5, 5e6, 1000, 280.16, 0.02)
        model = eq.Model(tuple(points), ())
        self.assertEqual(eq.diagnose(state(temperature_k=280.13, temperature_uncertainty_k=0.01), model)["hydrate"], "indeterminate")

    def test_duplicate_json_field_cannot_override_a_measurement(self):
        with self.assertRaises(ValueError):
            json.loads('{"CH4": 0.9, "CH4": 1.0}', object_pairs_hook=eq.unique_fields)
