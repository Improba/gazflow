import unittest

from raffinement import margins


def run(x):
    return {"series": {"model_stamp": {"network_sha256": "a" * 64, "version": "test",
                                       "model_options": {"pipe_storage": "isothermal"}},
                       "accepted_steps": 2, "samples": [
                           {"time_s": t, "values": {"state": {"pressure_pa_abs": {"d": p}}}}
                           for t, p in ((2, x), (4, 4200000))]},
            "cells": {"line": 8}}


class ReplayTest(unittest.TestCase):
    def setUp(self):
        self.data = {"runs": [run(4194000), run(4198000)],
                     "stop": {"reason": "run_budget"},
                     "differences": [{"common_times": 2, "max_node_pressure_pa": 4000}]}

    def test_change_at_common_times_and_unfinished_refinement(self):
        r = margins(self.data, "d", "min", 4197000)
        self.assertEqual([x["margin_pa"] for x in r["grids"]], [-3000, 1000])
        self.assertEqual(r["grids"][1]["observed_change_pa"], 4000)
        self.assertIn("run_budget", r["coverage_issues"])
        self.assertNotIn("decision", r)
        upper = margins(self.data, "d", "max", 4197000)
        self.assertEqual(upper["grids"][0]["margin_pa"], -3000)

    def test_truncation_or_mixed_networks(self):
        for update in (lambda s: s.update(accepted_steps=9),
                       lambda s: s["model_stamp"].update(network_sha256="b" * 64),
                       lambda s: s["samples"][-1].update(time_s=5)):
            self.setUp()
            update(self.data["runs"][1]["series"])
            with self.assertRaises(ValueError):
                margins(self.data, "d", "max", 4197000)

    def test_inconsistent_difference(self):
        self.data["differences"][0]["max_node_pressure_pa"] = 3999
        with self.assertRaises(ValueError):
            margins(self.data, "d", "min", 4197000)
