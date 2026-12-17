"""Negative controls for the 24-hour B14 decision."""
from copy import deepcopy
import unittest

from check_active_day import matrix, reasons, ACTIVE, OBSERVABLES


def complete():
    full = dict(complete=288, partial=0, missing=0)
    row = {
        "trace_sha256": "a" * 64, "size": 40, "variant": "peak", "hours": list(range(1, 25)),
        "outcome": {"initial_equilibrium": True},
        "margins": {"source_1/min_pa": [1., 300.]},
        "initial_kg": 1000., "final_kg": 1001., "boundary_kg": 1.,
        "residual_kg": 1e-8, "failures": {}, "pressure_min_pa": 1.,
        "balance": {
            "residual": {"signed_kg": 1e-8, "absolute_kg": 2e-8, "coverage": full},
            "accepted": {key: {"coverage": full} for key in OBSERVABLES},
            "accepted_steps": 288, "last_accepted_time_s": 86400.,
            "stations": {name: {
                "modes": {"compression": 288},
                "margins": [{"min_si": 2., "observed_steps": 288, "violated_steps": 0}],
            } for name in ACTIVE[40]},
        },
    }
    return row


class Day(unittest.TestCase):
    def test_complete(self):
        self.assertEqual(reasons(complete()), [])

    def test_rejects_bad_coverage_balance_pressure_and_incomplete_day(self):
        for key, value in [
            ("hours", list(range(2, 25))), ("hours", [1] * 24),
            ("final_kg", 999.), ("residual_kg", 1.01e-7),
            ("residual_kg", float("nan")), ("pressure_min_pa", -2.),
            ("failures", {"surge": 7200}), ("error", "interrupted"),
        ]:
            with self.subTest(key=key):
                self.assertTrue(reasons(dict(complete(), **{key: value})))
        case = complete()
        case["balance"]["last_accepted_time_s"] = 86399
        self.assertTrue(reasons(case))

    def test_rejects_unserved_or_unobserved_machine(self):
        for update in [
            {"modes": {"compression": 287, "bypass": 1}},
            {"margins": []},
            {"margins": [{"min_si": 2., "observed_steps": 287, "violated_steps": 0}]},
            {"margins": [{"min_si": 2., "observed_steps": 288, "violated_steps": 1}]},
        ]:
            case = complete()
            next(iter(case["balance"]["stations"].values())).update(update)
            self.assertTrue(reasons(case))

    def test_requires_exactly_nine_unique_cases(self):
        rows = [dict(complete(), size=n, variant=v)
                for n in ACTIVE for v in ("nominal", "peak", "outage")]
        for row in rows:
            row["stamp"] = {"network_sha256": str(row["size"]), "boundaries_sha256": row["variant"]}
        self.assertEqual(len(matrix(rows)), 9)
        duplicate = deepcopy(rows)
        duplicate[0]["stamp"] = rows[1]["stamp"]
        with self.assertRaises(ValueError):
            matrix(duplicate)
        for subset in [rows[:-1], [*rows, deepcopy(rows[0])],
                       [*rows[:-1], dict(rows[-1], size=582)]]:
            with self.assertRaises(ValueError):
                matrix(subset)

    def test_requires_consistent_margins_and_trajectory(self):
        for key, value in [("margins", {}), ("margins", {"x/min_pa": [-1., 10.]}),
                           ("trace_sha256", None), ("trace_sha256", "z" * 64)]:
            with self.subTest(key=key):
                self.assertTrue(reasons(dict(complete(), **{key: value})))

    def test_replay_preserves_everything_but_time(self):
        from check_active_day import compare
        case = complete()
        replay = dict(case, elapsed_s=4.)
        compare([case], [replay])
        replay["trace_sha256"] = "b" * 64
        with self.assertRaises(ValueError):
            compare([case], [replay])
