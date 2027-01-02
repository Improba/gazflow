"""Synthetic controls for the 105 replay audit, independent of Rust logs."""
import unittest

import audit


class Control(unittest.TestCase):
    def setUp(self):
        self.case = audit.inputs()["wheel"]
        self.exact = audit.score.loop.reference(self.case, 32)
        self.rows = []
        for i, (p, q, m) in enumerate(self.exact):
            pressures = {k: v+3e6 for k, v in p.items()}
            flows = {e["id"]: [q[e["id"], e[k]] for k in ("from", "to")]
                     for e in self.case["network"]["edges"]}
            self.rows.append([i/32, pressures, flows, m])

    def test_calendar_and_front(self):
        # The exact ramp is linear between 8 Hz observations.
        for hz in (8, 16, 32):
            rows = self.rows[::32//hz]
            dense = list(audit.expand(rows, hz))
            self.assertEqual(dense[::32//hz], rows)
            front = audit.front(rows, self.exact, hz)
            self.assertEqual(front["status"], "pass")
            self.assertAlmostEqual(front["phase_s"], 0.)
            self.assertAlmostEqual(front["width_error_s"], 0.)
            self.assertEqual(front["misses"], 0)
        self.rows[33][0] = 1.
        with self.assertRaisesRegex(ValueError, "calendar"):
            list(audit.expand(self.rows, 32))

    def test_unresolved(self):
        for row in self.rows:
            row[1]["n1"] = 3e6
        self.assertEqual(audit.front(self.rows, self.exact, 32)["status"], "unresolved")

    def test_unsampled_error(self):
        self.rows[35][1]["n1"] += 1e4
        self.rows[35][3] += .002
        self.assertTrue(audit.score.loop.score(self.case, self.rows[::4], 8)["passed"])
        dense = audit.score.loop.score(self.case, self.rows, 32)
        self.assertEqual(dense["failed"], [("Pa", "n1")])
        self.assertAlmostEqual(dense["inventory_kg"], .002)

    def test_incomplete_and_duplicate(self):
        arm = "A16"
        grid = {"max_cell_length_m": audit.H, "step_s": 1/16}
        refusal = {"InverseCourant": {"pipe": 0, "floor_s": 450/16/400/(2-2**.5)}}
        row = dict(id="wheel", arm=arm, grid=grid, refusal=refusal)
        line = "W105 " + audit.json.dumps(row)
        with self.assertRaisesRegex(ValueError, "missing run"):
            audit.audit([line])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            audit.audit([line, line])
        row["trace"] = self.rows
        with self.assertRaisesRegex(ValueError, "forbidden run"):
            audit.grid(self.case, row)

    def test_constant_pressure_failure(self):
        # The wheel ramp from 6.5 to 10 seconds has weight 1/7 at 7 s.
        source = self.rows[7*32][1]
        source["n0"] = (1-1/7)*3e6 + (1/7)*3e6
        with self.assertRaisesRegex(ValueError, "incompatible sample"):
            audit.score.loop.score(self.case, self.rows, 32)
        failures = audit.fixed_pressure(self.case, self.rows)
        self.assertEqual(len(failures), 1)
        self.assertEqual(failures[0]["time_s"], 7.)
        self.assertNotEqual(source["n0"], 3e6)
        source["n0"] += .001
        with self.assertRaisesRegex(ValueError, "unexplained pressure error"):
            audit.fixed_pressure(self.case, self.rows)

    def test_inventory_interpolation(self):
        # Q = 2t, m = t². D = Δt²/4, attained at the midpoint.
        exact = [(None, None, (i/32)**2) for i in range(321)]
        self.assertEqual(audit.mass_interpolation(exact), {8: 1/256, 16: 1/1024})

    def test_direction(self):
        def result(p, q, m):
            return {"primary": {"maximum": {"Pa": p, "kg/s": q}, "inventory_kg": m}}
        graph = {"A": result(2., 2., 2.), "C": result(1., 2., 3.)}
        self.assertEqual(audit.changes([graph], "AC"), [[1, 0, 0], [0, 1, 0], [0, 0, 1]])


if __name__ == "__main__":
    unittest.main()
