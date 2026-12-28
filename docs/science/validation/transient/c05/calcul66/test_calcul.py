import json
import unittest

from campagne import verify_start
from performance import costs
from sondes import matched, front, samples, HERE, NODES


def report(name):
    return json.loads((HERE/(name+".json")).read_bytes())


class Proof(unittest.TestCase):
    def test_scopes_and_counterexamples(self):
        days = report("journees")
        self.assertEqual(set(days), {"1590", "2476"})
        for code, count in (("1590", 270), ("2476", 268)):
            case = days[code]
            self.assertFalse(case["original_passed"])
            self.assertTrue(case["width"]["passed"])
            self.assertTrue(case["common_start"]["passed"])
            self.assertFalse(case["time"]["probes"]["under_5_pa"])
            self.assertEqual(case["time"]["hourly"]["under_5_pa"], code == "1590")
            self.assertEqual([case["refused"][k]["steps"] for k in ("75", "37.5")], [1, 0])
            self.assertEqual(len(case["runs"]), 5)
            for kind, run in case["runs"].items():
                self.assertEqual(run["count"], 0 if kind == "uniform" else count)
                self.assertTrue(run["gates"]["limits_and_mass"])
                self.assertLessEqual(run["balance_kg"], 1e-7)
            for k in ("width", "time", "common_start"):
                comp = case[k]
                self.assertEqual(comp["hourly"]["pairs"], 4197*24)
                self.assertEqual(comp["probes"]["pairs"], 8*comp["probes"]["dates"])
                self.assertEqual(comp["passed"], max(comp["hourly"]["gap_pa"],
                                                     comp["probes"]["gap_pa"]) < 5)

    def test_early_front(self):
        for code, result in report("maillage").items():
            self.assertEqual(result["common_dates"], 64)
            self.assertEqual(result["nodes"]["pairs"], 4197*64)
            self.assertEqual(result["coarse"]["origin"], result["fine"]["origin"])
            self.assertTrue(result["passed"])
            self.assertLess(result["nodes"]["gap_pa"], 5)
            self.assertFalse(result["cross_mesh"]["excursion"]["under_5_pa"])
            self.assertEqual(result["cross_mesh"]["absolute"]["under_5_pa"], code == "1590")

    def test_historical_and_indexed_paths(self):
        perf = report("performance")
        paired = report("abba")
        self.assertEqual(paired["trajectory"], perf["trajectory"])
        self.assertEqual(list(paired["runs"]), ["A1", "B1", "B2", "A2"])
        self.assertEqual(perf["observed_steps"], 1179)
        self.assertGreater(perf["previous"]["probes"]["gap_pa"], 51)
        self.assertTrue(perf["previous"]["hourly"]["under_5_pa"])
        self.assertEqual(perf["runs"]["serie"]["costs"]["transport_serial"]["calls"], 5920)
        self.assertEqual(perf["runs"]["parallele"]["costs"]["transport_two_blocks"]["calls"], 5920)

    def test_floating_zone(self):
        baseline = report("espace")
        for code, result in report("poche").items():
            native = baseline[code]
            self.assertEqual(native["selection"], result["selection"])
            self.assertEqual(result["anchor_pa"], native["runs"]["2000"]["steady_pocket_pa"])
            self.assertGreater(native["comparisons"]["500-250"]["absolute"]["gap_pa"], 5)
            for m, row in result["runs"].items():
                self.assertEqual(row["initial"], native["runs"][m]["initial"])
                self.assertEqual(row["steps"], 32)
            for quantity in ("absolute", "excursion"):
                deltas = [result["comparisons"][f"{2*m}-{m}"][quantity]["gap_pa"]
                          for m in (1000, 500, 250, 125)]
                self.assertTrue(all(x > y for x, y in zip(deltas, deltas[1:])))
                self.assertLess(deltas[-2], 5)


class Audit(unittest.TestCase):
    def test_hidden_peak_and_unobserved_dates(self):
        a = {75: {"p": 20}, 86400: {"p": 18}}
        b = {37.5: {"p": 80}, 75: {"p": 15}, 86400: {"p": 18}}
        result = matched(a, b)
        self.assertEqual(result["gap_pa"], 5)
        self.assertFalse(result["under_5_pa"])
        self.assertEqual(result["steps_only_right"], 1)
        self.assertEqual(result["max_interval_s"], 86400-75)
        with self.assertRaises(ValueError):
            matched(a, {86400: {"p": 18}})

    def test_phase_is_an_interval(self):
        a = {75: {"p": 9}, 150: {"p": 7}, 300: {"p": 6}}
        b = {37.5: {"p": 9}, 75: {"p": 8}, 300: {"p": 6}}
        self.assertEqual(front(a, b, 10, "p")["phase_interval_s"], [0, 112.5])
        self.assertIsNone(front({300: {"p": 10}}, b, 10, "p")["phase_interval_s"])

    def test_unreliable_probe(self):
        step = dict(t_s=75, **dict.fromkeys(NODES, 1.))
        step.update(pocket=step.copy(), p=dict.fromkeys(NODES.values(), 1.))
        self.assertEqual(len(samples(dict(steps=[step]))[75]), 8)
        step["p"]["sink_309"] = 2.
        with self.assertRaises(ValueError):
            samples(dict(steps=[step]))

    def test_startup_ceiling(self):
        day = dict(windows=[], post_jump=dict(span_s=300., max_seconds=18.75),
                   steps=[dict(t_s=18.75), dict(t_s=37.5)])
        verify_start(day, 75)
        day["steps"][1]["t_s"] += 1
        with self.assertRaises(ValueError):
            verify_start(day, 75)

    def test_profile_requires_all_observations(self):
        day = dict(steps=[dict(t_s=t, detailed=True) for t in (75, 150)])
        logs = ['COUT 75 {"mix":[1,2]}', 'COUT 150 {"mix":[2,1]}']
        self.assertEqual(costs(logs, day, True)["mix"], dict(calls=3, seconds=3e-9))
        with self.assertRaises(ValueError):
            costs(logs[:1], day, True)
