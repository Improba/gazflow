import json
from math import inf, nextafter
import unittest

import pointwise as p


def point(index, value=9.998):
    return dict(series=p.H2, observation=index, temperature_k=300., pressure_pa_abs=10e6,
                measured=10., expanded_uncertainty=.001, calculated=value)


def line(kind, item):
    return f"E03_{kind} {json.dumps(item)}"


class PointwiseTest(unittest.TestCase):
    def setUp(self):
        self.source = dict(series=p.H2, count=2, csv_sha256="a" * 64)
        self.header = "test normal_hydrogen_mass_density_soba_span ... " + line("SOURCE", self.source)
        self.expected = {p.H2: self.source}
        self.rows = [point(1), point(2, 10.001)]
        self.reference = [(300., 10e6, 10., .001, row["calculated"]) for row in self.rows]

    def test_equal_coordinates_do_not_collapse_source_rows(self):
        log = "\n".join([self.header, *(line("POINT", row) for row in reversed(self.rows))])
        rows = p.read_lab_log(log, self.expected)[p.H2]
        result = p.compare_series(rows, self.reference)
        self.assertEqual(len(result["observations"]), 2)
        self.assertEqual(result["disagreements"], [])
        self.assertEqual(result["max_absolute_difference"], 0.)
        self.assertEqual(result["rust_outside_U"], [1])
        self.assertEqual(result["non_regression_failures"], [])

    def test_missing_duplicate_or_wrongly_attributed_records_fail(self):
        cases = [
            [self.header, line("POINT", self.rows[0])],
            [self.header, *(line("POINT", row) for row in self.rows), line("POINT", self.rows[0])],
            [self.header, self.header, *(line("POINT", row) for row in self.rows)],
            [line("SOURCE", self.source | {"csv_sha256": "b" * 64}), *(line("POINT", row) for row in self.rows)],
            [self.header, line("POINT", self.rows[0] | {"series": p.CO2}), line("POINT", self.rows[1])],
            [self.header, 'E03_POINT {"series":"h2_density","observation":1,"observation":2}'],
        ]
        for records in cases:
            with self.subTest(records=records):
                with self.assertRaises(ValueError):
                    p.read_lab_log("\n".join(records), self.expected)

    def test_swapped_values_preserve_aggregate_but_fail_at_each_row(self):
        observed = {1: self.rows[0] | {"calculated": self.rows[1]["calculated"]},
                    2: self.rows[1] | {"calculated": self.rows[0]["calculated"]}}
        self.assertEqual(p.compare_series(observed, self.reference)["disagreements"], [1, 2])

    def test_units_and_nonfinite_observations_are_rejected(self):
        for field, value in (("pressure_pa_abs", 10e3), ("temperature_k", 301.),
                             ("expanded_uncertainty", .1), ("calculated", inf)):
            with self.subTest(field=field):
                with self.assertRaises(ValueError):
                    p.compare_row(self.rows[0] | {field: value}, self.reference[0])

    def test_uncertainty_boundary_is_checked_even_with_numerical_agreement(self):
        measurement, uncertainty = 8., 1 / 512
        boundary = measurement + uncertainty
        row = point(1, nextafter(boundary, inf)) | {"measured": measurement, "expanded_uncertainty": uncertainty}
        result = p.compare_row(row, (300., 10e6, measurement, uncertainty, boundary))
        self.assertLess(abs(result["rust_minus_reconstructed"]) / measurement, p.LOG_RESOLUTION)
        self.assertTrue(result["non_regression_pass"])
        self.assertTrue(result["rust_outside_U"])
        self.assertFalse(result["reconstructed_outside_U"])
        self.assertFalse(result["agreement"])
