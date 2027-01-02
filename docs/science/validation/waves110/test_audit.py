"""Synthetic and independent delay controls, without a Rust log."""
import math
import unittest

import audit


class Control(unittest.TestCase):
    def test_budget(self):
        candidates = [(.2, 20, "a"), (.1, 50, "b"), (.1, 40, "c"), (.1, 40, "d")]
        self.assertEqual(audit.selection(candidates, 39), "a")
        self.assertEqual(audit.selection(candidates, 40), "c")
        self.assertEqual(audit.selection(candidates, 50), "c")
        with self.assertRaises(ValueError):
            audit.selection(candidates, 19)

    def test_candidate_tampering(self):
        case = audit.inputs()["bowtie"]
        lengths = [e["length_m"] for e in case["network"]["edges"]]
        gamma = 2-math.sqrt(2)
        trials = []
        for hz in (8, 16, 32):
            cap = gamma*400/hz/1.000001
            counts = [math.ceil(x/cap) for x in lengths]
            floor = max(x/n/400/gamma for x, n in zip(lengths, counts))
            modes = dict(audit.previous.rates(lengths, counts, hz))
            i, f = max(modes, key=lambda k: abs(modes[k]))
            rate = modes[i, f]
            worst = dict(pipe=i, frequency_hz=f, lag_rad_s=rate.imag,
                         attenuation_per_s=-rate.real, error_per_s=abs(rate))
            grid = dict(step_s=1/hz, max_cell_length_m=cap)
            trials.append(dict(Ok=dict(grid=grid, cells=sum(counts), steps=10*hz,
                                       floor_s=floor, worst=worst)))
        trials.append({"Err": "Steps"})
        self.assertEqual(len(list(audit.verify_trials(case, trials))), 3)
        trials[1]["Ok"]["cells"] -= 1
        with self.assertRaisesRegex(ValueError, "geometry"):
            list(audit.verify_trials(case, trials))
        trials[1]["Ok"]["cells"] += 1
        trials[1]["Ok"]["worst"]["lag_rad_s"] *= -1
        with self.assertRaisesRegex(ValueError, "mode"):
            list(audit.verify_trials(case, trials))
        trials[-1] = {"Err": "Cells"}
        with self.assertRaisesRegex(ValueError, "64 Hz"):
            list(audit.verify_trials(case, trials))

    def test_incomplete(self):
        with self.assertRaisesRegex(ValueError, "missing run"):
            audit.audit([])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            audit.audit(['W110 {"arm":"D","id":"delta"}'] * 2)

    def test_transfer_requires_strict_improvement(self):
        def run(cost, p, q, m):
            return {"cell_steps": cost, "primary":
                    {"maximum": {"Pa": p, "kg/s": q}, "inventory_kg": m}}
        baseline = run(2, 2, 2, 2)
        self.assertTrue(audit.improved({"D": baseline, "P": run(1, 1, 1, 1)}))
        for i in range(4):
            values = [1] * 4
            values[i] = 2
            self.assertFalse(audit.improved({"D": baseline, "P": run(*values)}))

    def test_delays_and_strict_pressure(self):
        for name in audit.RESERVED:
            case = audit.inputs()[name]
            rows = []
            for i, (p, q, mass) in enumerate(audit.previous.score.loop.reference(case, 32)):
                flows = {e["id"]: [q[e["id"], e[k]] for k in ("from", "to")]
                         for e in case["network"]["edges"]}
                rows.append([i/32, {k: v+3e6 for k, v in p.items()}, flows, mass])
            plan = {"grid": {}, "steps": 320, "cells": 1}
            trace = dict(rows=rows, id=name, method="tr_bdf2", hz=32, factors=1,
                         step_kg=0., cumulative_kg=0.)
            row = dict(trace=trace, grid=plan["grid"], assessment=plan)
            result = audit.evaluate(case, row, plan)
            self.assertTrue(result["strict_pass"])
            self.assertEqual(result["front"]["misses"], 0)
            rows[1][1]["n0"] += 5e-10
            with self.assertRaisesRegex(ValueError, "incompatible sample"):
                audit.evaluate(case, row, plan)


if __name__ == "__main__":
    unittest.main()
