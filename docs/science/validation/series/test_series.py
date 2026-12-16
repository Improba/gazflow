"""Contrôles A05 à partir de séries synthétiques aux résultats vérifiables à la main."""

from copy import deepcopy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from compare_series import InvalidSeries, check_files, compare


UNITS = {"pressure_pa_abs": "Pa_abs", "mass_flow_kg_s": "kg/s", "linepack_kg": "kg"}


def series_pair(expected, measured, *, quantity="pressure_pa_abs", absolute=0, relative=0, limit=5_100_000):
    common = {
        "case_id": "closed-form-example",
        "input_sha256": "a" * 64,
        "object_id": "aval",
        "quantity": quantity,
        "unit": UNITS[quantity],
        "role": "predicted",
        "times_s": [3600 * i for i in range(len(expected))],
    }
    reference = {
        **deepcopy(common),
        "values": list(expected),
        "kind": "constructed",
        "source": {
            "name": "Cas construit à la main",
            "version": "1",
            "url": None,
            "license": "CC0-1.0",
            "sha256": "b" * 64,
            "method": "Consigne constante et écarts synthétiques explicitement fixés.",
        },
        "criteria": {
            "absolute": absolute,
            "relative": relative,
            "limit": limit,
            "justification": "Seuils choisis pour contrôler chaque branche du comparateur.",
        },
    }
    observed = {**common, "values": list(measured), "engine_revision": "c" * 40}
    return reference, observed


class ExactGridSeriesTests(unittest.TestCase):
    def test_signed_bias_and_nearest_rank_p95(self):
        # Sur 20 résidus, le 19e en valeur absolue vaut 8 Pa, le 20e vaut 10 Pa.
        reference, observed = series_pair(
            [5_000_000] * 20,
            [5_000_000] * 18 + [4_999_992, 5_000_010],
            absolute=10,
        )
        result = compare(reference, observed)
        self.assertIs(result["passed"], True)
        self.assertEqual(result["n"], 20)
        self.assertAlmostEqual(result["bias"], 0.1)
        self.assertEqual(result["max_absolute_error"], 10)
        self.assertEqual(result["p95_absolute_error"], 8)
        self.assertEqual(result["outside_tolerance"], 0)
        self.assertEqual(result["decision_mismatches"], 0)
        self.assertEqual(result["kind"], "constructed")
        self.assertEqual(result["physical_validation"], "not_assessed")

    def test_mass_flow_uses_larger_of_absolute_and_relative_tolerance_at_zero_and_in_reverse(self):
        # Aux débits ±4, la tolérance est de 0,50 kg/s. À zéro, elle vaut 0,25 kg/s.
        reference, observed = series_pair(
            [-4, 0, 4], [-3.5, 0.25, 3.5],
            quantity="mass_flow_kg_s", absolute=0.25, relative=0.125, limit=10,
        )
        self.assertIs(compare(reference, observed)["passed"], True)
        observed["values"] = [-3.375, 0.25, 3.5]
        result = compare(reference, observed)
        self.assertIs(result["passed"], False)
        self.assertEqual(result["outside_tolerance"], 1)
        self.assertEqual(result["decision_mismatches"], 0)

    def test_linepack_detects_both_directions_of_decision_inversion_inside_error_tolerance(self):
        reference, observed = series_pair(
            [99, 100, 101], [100, 99, 102], quantity="linepack_kg", absolute=2, limit=100,
        )
        result = compare(reference, observed)
        self.assertIs(result["passed"], False)
        self.assertEqual(result["decision_mismatches"], 2)
        self.assertEqual(result["outside_tolerance"], 0)

    def test_valid_provenance_types_remain_visible(self):
        # Les étiquettes de mesure et de code tiers sont simulées uniquement pour vérifier le contrat.
        for kind in ("measurement", "independent_solver"):
            with self.subTest(kind=kind):
                reference, observed = series_pair([5_000_000], [5_000_000])
                reference["kind"] = kind
                reference["source"]["url"] = "https://example.org/reference-series.csv"
                result = compare(reference, observed)
                self.assertIs(result["passed"], True)
                self.assertEqual(result["kind"], kind)
                if kind == "independent_solver":
                    self.assertEqual(result["physical_validation"], "not_assessed")

    def test_hour_shift_or_missing_hour_fails_exact_alignment(self):
        for times, values in (([3600, 7200, 10800], [100, 101, 102]), ([0, 7200], [100, 102])):
            with self.subTest(times=times):
                reference, observed = series_pair([100, 101, 102], [100, 101, 102])
                observed.update(times_s=times, values=values)
                with self.assertRaises(InvalidSeries):
                    compare(reference, observed)

    def test_invalid_calendar_and_values_fail_even_when_shared(self):
        cases = [
            ([], []),
            ([0, 0], [100, 101]),
            ([3600, 0], [100, 101]),
            ([-3600, 0], [100, 101]),
            ([0, 3600], [100]),
            ([0, 3600], [100, float("nan")]),
            ([0, 3600], [100, float("inf")]),
        ]
        for times, values in cases:
            with self.subTest(times=times, values=values):
                reference, observed = series_pair([100, 101], [100, 101])
                reference.update(times_s=times, values=values)
                observed.update(times_s=times, values=values)
                with self.assertRaises(InvalidSeries):
                    compare(reference, observed)

    def test_comparability_and_integrity_reject_invalid_observation_metadata(self):
        cases = {
            "case_id": "different-case",
            "object_id": "different-object",
            "unit": "bar",
            "input_sha256": "d" * 64,
            "engine_revision": "z" * 40,
        }
        for field, altered in cases.items():
            with self.subTest(field=field):
                reference, observed = series_pair([100], [100])
                observed[field] = altered
                with self.assertRaises(InvalidSeries):
                    compare(reference, observed)

    def test_imposed_input_cannot_serve_as_reference_or_observation(self):
        for index in (0, 1):
            with self.subTest(side=index):
                pair = series_pair([100], [100])
                pair[index]["role"] = "prescribed"
                with self.assertRaises(InvalidSeries):
                    compare(*pair)

    def test_missing_source_and_invalid_provenance_are_rejected(self):
        for field in ("name", "license", "method", "sha256"):
            with self.subTest(field=field):
                reference, observed = series_pair([100], [100])
                del reference["source"][field]
                with self.assertRaises(InvalidSeries):
                    compare(reference, observed)
        for url in (None, "http://example.org/reference-series.csv"):
            with self.subTest(url=url):
                reference, observed = series_pair([100], [100])
                reference["kind"] = "measurement"
                reference["source"]["url"] = url
                with self.assertRaises(InvalidSeries):
                    compare(reference, observed)


    def test_file_provenance(self):
        with tempfile.TemporaryDirectory() as root:
            ref, obs, src, inputs = [Path(root) / name for name in ("ref", "obs", "source", "inputs")]
            src.write_bytes(b"Analytical reference")
            inputs.write_bytes(b"Test conditions")
            expected, actual = series_pair([100], [100])
            expected["input_sha256"] = actual["input_sha256"] = hashlib.sha256(inputs.read_bytes()).hexdigest()
            expected["source"]["sha256"] = hashlib.sha256(src.read_bytes()).hexdigest()
            ref.write_text(json.dumps(expected))
            obs.write_text(json.dumps(actual))
            self.assertTrue(check_files(ref, obs, src, inputs)["passed"])
            for path in (src, inputs):
                original = path.read_bytes()
                path.write_bytes(original + b"!")
                with self.assertRaises(InvalidSeries):
                    check_files(ref, obs, src, inputs)
                path.write_bytes(original)

    def test_inputs_alone_cannot_be_the_source_of_the_reference(self):
        ref, obs = series_pair([100], [100])
        ref["source"]["sha256"] = ref["input_sha256"]
        with self.assertRaises(InvalidSeries):
            compare(ref, obs)

    def test_reference_cannot_be_its_own_observation(self):
        ref, obs = series_pair([100], [100])
        ref["engine_revision"] = obs["engine_revision"]
        with self.assertRaises(InvalidSeries):
            compare(ref, ref)

    def test_invalid_frozen_criteria(self):
        for key, value in [("absolute", -1), ("relative", True), ("limit", float("inf")), ("justification", "")]:
            ref, obs = series_pair([100], [100])
            ref["criteria"][key] = value
            with self.assertRaises(InvalidSeries):
                compare(ref, obs)


if __name__ == "__main__":
    unittest.main()
