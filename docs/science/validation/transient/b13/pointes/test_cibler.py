import unittest
from cibler import cli_target, target


class Ciblage(unittest.TestCase):
    def setUp(self):
        self.rows = [dict(time_s=t, linepack_kg=10 + (t - 180)**2) for t in (60, 200, 300)]

    def test_irregular_grid(self):
        self.assertEqual(target(self.rows), 180)
        self.assertEqual([r["time_s"] for r in self.rows], [60, 200, 300])

    def test_no_extrapolation(self):
        for rows in [[], self.rows[:2], self.rows[::-1],
                     [self.rows[0], self.rows[1], dict(time_s=300, linepack_kg=410)],
                     [self.rows[0], self.rows[1], dict(time_s=300, linepack_kg=float("nan"))]]:
            with self.assertRaises(ValueError):
                target(rows)

    def test_local_result(self):
        data = dict(status="converged", accepted_step_count=3, accepted_steps=self.rows,
                    summary=dict(accepted_steps=3, requested_end_s=300,
                                 accepted=dict(linepack_kg=dict(coverage=dict(complete=3)))))
        envelope = dict(schema_version="gazflow-calculation-result/v1", kind="transient", result=data)
        self.assertEqual(cli_target(envelope), 180)
        for key, value in (("status", "not_converged"), ("accepted_step_count", 4)):
            with self.assertRaises(ValueError):
                cli_target(dict(envelope, result=dict(data, **{key: value})))
