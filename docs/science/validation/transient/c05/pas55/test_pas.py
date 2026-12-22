import json
from pathlib import Path
import unittest

from controler import hourly, judge, largest_step, same_steps, spread

RESULT = json.loads((Path(__file__).resolve().parent / "resultats.json").read_text())


class Refinement(unittest.TestCase):
    def test_every_whole_hour_is_required(self):
        steps = [dict(t_s=3600.*h, p={"n": 1.}) for h in range(1, 25)]
        self.assertEqual(len(hourly(dict(steps=steps))), 24)
        with self.assertRaises(ValueError):
            hourly(dict(steps=steps[:-1]))

    def test_spread_keeps_place_and_time(self):
        a = {1.: {"m": 5., "n": 2.}, 2.: {"m": 5., "n": 2.}}
        b = {1.: {"m": 5., "n": 3.}, 2.: {"m": 1., "n": 2.}}
        self.assertEqual(spread(a, b), dict(pressure_pa=4., node="m", at_s=2.))
        with self.assertRaises(ValueError):
            spread(a, {1.: {"m": 5.}, 2.: {"m": 5.}})

    def test_one_excursion_on_one_fine_grid_refuses(self):
        good, bad = dict(all_steps_pass=True), dict(all_steps_pass=False)
        gaps = {"300-150": dict(pressure_pa=2.), "150-75": dict(pressure_pa=1.)}
        self.assertTrue(all(judge({300: good, 150: good, 75: good}, gaps).values()))
        self.assertFalse(judge({300: good, 150: good, 75: bad}, gaps)["fine_grids_within_limits"])
        gaps["150-75"]["pressure_pa"] = 2.
        self.assertFalse(judge({300: good, 150: good, 75: good}, gaps)["spread_decreases"])

    def test_steps(self):
        self.assertEqual(largest_step(dict(steps=[dict(t_s=75.), dict(t_s=200.)])), 125.)
        self.assertTrue(same_steps([dict(t_s=1.)], [dict(t_s=1., p={})]))
        self.assertFalse(same_steps([dict(t_s=1.)], [dict(t_s=1. + 1e-15)]))

    def test_published_verdicts(self):
        for run in RESULT["nominations"].values():
            gaps, verdict = run["spread"], run["verdict"]
            self.assertTrue(verdict["fine_grids_within_limits"] and verdict["unchanged_at_300_s"])
            self.assertEqual(verdict["spread_decreases"],
                             gaps["150-75"]["pressure_pa"] < gaps["300-150"]["pressure_pa"])
            for grid in run["grids_s"].values():
                self.assertEqual((grid["steps_outside_pressure"], grid["flow_excursions"]), (0, {}))
        self.assertFalse(RESULT["nominations"]["2476"]["verdict"]["spread_decreases"])


if __name__ == "__main__":
    unittest.main()
