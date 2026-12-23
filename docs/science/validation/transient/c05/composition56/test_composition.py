import json
from pathlib import Path
import unittest

from controler import CODES, decreasing, frozen, gaps, judge, pairs, pressures

RESULT = json.loads((Path(__file__).resolve().parent / "resultats.json").read_text())


def spread(*rms, hours=24):
    return {str(i): dict(hours=hours, moving_nodes=dict(rms_pa=r), all_nodes=dict(max_pa=r))
            for i, r in enumerate(rms)}


class Coupling(unittest.TestCase):
    def test_a_node_is_frozen_only_when_its_pressure_stops(self):
        held = frozen({1.: dict(a=5., b=5.), 2.: dict(a=5., b=6.), 3.: dict(a=7., b=8.)})
        self.assertEqual(held, {1.: {"a"}, 2.: {"a"}, 3.: set()})

    def test_exclusion_changes_the_worst_node(self):
        a, b = {1.: dict(a=0., b=0.)}, {1.: dict(a=3., b=1.)}
        self.assertEqual(gaps(a, b)["node"], "a")
        self.assertEqual(gaps(a, b, {1.: {"a"}})["max_pa"], 1.)
        with self.assertRaises(ValueError):
            gaps(a, b, {1.: {"a", "b"}})

    def test_a_refused_day_never_gives_a_verdict(self):
        late = {**spread(9., 8.), "2": spread(7., hours=18)["0"]}
        verdict = judge(dict(predicted=[True]*4), dict(lagged=late, predicted=spread(3., 2., 1.)))
        self.assertIsNone(verdict["smaller_than_lagged"])
        self.assertIsNone(verdict["pas55_criterion"]["lagged"])
        self.assertTrue(verdict["moving_rms_decreases"])
        verdict = judge(dict(predicted=[True]*4), dict(lagged=late, predicted=spread(10., 2., 1.)))
        self.assertIs(verdict["smaller_than_lagged"], False)

    def test_a_day_without_outcome_is_refused(self):
        with self.assertRaises(ValueError):
            pressures(dict(steps=[]))
        with self.assertRaises(ValueError):
            pressures(dict(refusal={}, steps=[dict(t_s=7200., p={})]))

    def test_published_verdicts(self):
        for code in CODES:
            run = RESULT[code]
            early = run["spread"]["predicted"]
            self.assertTrue(decreasing([p["moving_nodes"]["rms_pa"] for p in early.values()]))
            self.assertTrue(all(p["hours"] == 24 for p in early.values()))
            self.assertTrue(all(g["all_steps_pass"] for g in run["grids_s"]["predicted"].values()))
            self.assertIn("refusal", run["grids_s"]["lagged"]["37.5"])
            self.assertIsNone(run["verdict"]["smaller_than_lagged"])
            self.assertIs(run["verdict"]["pas55_criterion"]["predicted"], code == "1590")
            shared = run["until_first_refusal"]
            for name, late in shared["lagged"].items():
                self.assertLess(shared["predicted"][name]["moving_nodes"]["rms_pa"],
                                late["moving_nodes"]["rms_pa"])


if __name__ == "__main__":
    unittest.main()
