"""Independent stage checks and negative controls without a solver log."""
import cmath
import math
import unittest

import evaluate as e

PIPES = {"sa": (5000, 0.6)}
LOADS = [[0, 0], [1, -1]]


def synthetic_plan():
    """One pipe, one second. Advance a 2 Hz Fourier mode through both stages."""
    gamma = 2 - math.sqrt(2)
    initial = -(1-gamma)**2/(gamma*(2-gamma))
    trials, ranking = [], []
    for steps in (8, 16, 32, 64):
        dt = 1/steps
        for fraction in (0.99*gamma, 1/1.75, 0.5, 0.25):
            dx = 400*dt*fraction
            grid = {"step_s": dt, "max_cell_length_m": dx}
            trials.append(grid)
            cells = math.ceil(5000/dx)
            if cells > 1024:
                ranking.append({"Err": "Cells"})
                continue
            h = 5000/cells
            u = 1j*gamma*dt*400/h*math.tan(2*math.pi*h/400)
            intermediate = (1-u)/(1+u)
            final = (initial+(1-initial)*intermediate)/(1+u)
            lag = 4*math.pi+cmath.phase(final)/dt
            decay = -math.log(abs(final))/dt
            worst = {"pipe": 0, "frequency_hz": 2, "lag_rad_s": lag,
                     "attenuation_per_s": decay, "error_per_s": math.hypot(lag, decay)}
            ranking.append({"Ok": {"grid": grid, "steps": steps, "cells": cells,
                                   "floor_s": h/(400*gamma), "worst": worst}})
    return {"trials": trials, "ranking": ranking}


class Checks(unittest.TestCase):
    def test_choice_and_budget(self):
        plan = synthetic_plan()
        report, chosen = e.screening(plan, PIPES, LOADS)
        self.assertEqual(report["selected_index"], 8)
        self.assertEqual((chosen["steps"], chosen["cells"]), (32, 690))
        self.assertEqual([i for i, t in enumerate(report["trials"]) if "refusal" in t],
                         [11, 12, 13, 14, 15])

    def test_altered_scores_and_refusals(self):
        plan = synthetic_plan()
        plan["ranking"][0]["Ok"]["worst"]["lag_rad_s"] = 0.
        with self.assertRaisesRegex(ValueError, "modal error"):
            e.screening(plan, PIPES, LOADS)
        plan = synthetic_plan()
        plan["ranking"][-1] = plan["ranking"][0]
        with self.assertRaisesRegex(ValueError, "cell budget"):
            e.screening(plan, PIPES, LOADS)
        plan = synthetic_plan()
        records = {"plan": plan, "selected": {"assessment": plan["ranking"][0]["Ok"]}}
        with self.assertRaisesRegex(ValueError, "different selection"):
            e.evaluate("synthetic", PIPES, LOADS, records)

    def test_reserved_front_and_missing_observations(self):
        name, pipes, loads = next(case for case in e.inputs() if case[0] == "reserved")
        exact = e.reference(pipes, loads, hz=e.HZ)["sj.s"]
        for values, expected in [(exact, "pass"), ([0.]*len(exact), "unresolved")]:
            fronts = list(e.crossings(values, exact, 1, hz=e.HZ, windows=e.FRONTS[name]))
            self.assertEqual([f["status"] for f in fronts], [expected, expected])
        with self.assertRaisesRegex(ValueError, "incomplete"):
            e.read([])


if __name__ == "__main__":
    unittest.main()
