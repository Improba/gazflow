import json
import unittest

from controle import Bench, gap
from corridor import HERE, HISTORY, TRAJECTORIES, bank, corridor, trajectory
from regler import FREEZE, observe, parameters


class Tests(unittest.TestCase):
    def test_command_transfers_to_the_local_classes(self):
        data = json.loads((HERE / "combine.json").read_bytes())
        stock = json.loads((HERE / "stock.json").read_bytes())
        selection = json.loads((HERE / "amont-resultat.json").read_bytes())
        self.assertTrue(data["passed"])
        self.assertLess(data["time"]["gap_pa"], 5)
        self.assertEqual(data["time"]["pairs"], 24 * 4197)
        self.assertEqual(data["delta_pa"], stock["request"]["history"][-1]["delta_pa"])
        for grid, tolerance in (("75", 0.05), ("37.5", 1.0)):
            row = data["runs"][grid]
            self.assertEqual(row["schedule"], stock["runs"]["07-fine"]["schedule"])
            self.assertEqual(row["origin_sha256"], selection["runs"]["front"+grid]["origin"])
            self.assertTrue(row["gates"]["limits_and_mass"])
            self.assertLessEqual(row["balance_kg"], 1e-7)
            self.assertLess(abs(row["stock_change_kg"]), tolerance)
            self.assertGreater(row["width_effect"]["gap_pa"], 5)

    def test_published_pressure_pairs_include_the_failed_selection(self):
        for prefix, depth, count, passed in [("front", 6, 32, False), ("amont", 24, 120, True)]:
            data = json.loads((HERE / f"{prefix}-resultat.json").read_bytes())
            self.assertEqual(data["depth_h"], depth)
            self.assertEqual(len(set(data["settings"]["pipes"])), count)
            self.assertEqual(data["settings"]["subdivisions"], 10)
            self.assertEqual(data["passed"], passed)
            for name, run in data["runs"].items():
                if name in TRAJECTORIES:
                    self.assertEqual(run["sha256"], HISTORY["runs"][name]["sha256"])
                self.assertLessEqual(run["balance_kg"], 1e-7)
                self.assertTrue(run["gates"]["limits_and_mass"])
            for name, row in data["gaps"].items():
                self.assertEqual(row["pairs"], 24 * 4197)
                self.assertEqual(row["gap_pa"] < 5, row["under_5_pa"])
                self.assertEqual(row["above_5_pa"] == 0, row["under_5_pa"])
                if name.startswith("milieu"):
                    self.assertFalse(row["under_5_pa"])
            self.assertEqual(data["passed"], all(
                data["gaps"][k]["under_5_pa"] for k in ("front75", "front37.5", "time")))

    def test_published_stock_sensitivities_and_cold_replays(self):
        data = json.loads((HERE / "stock.json").read_bytes())
        request, decision = data["request"], data["decision"]
        rows = request["history"]
        self.assertEqual(request, dict(parameters(rows[0]["delta_pa"]), history=rows))
        self.assertEqual(rows[0]["trajectory_sha256"], TRAJECTORIES["milieu75"])
        self.assertTrue(decision["verified"])
        self.assertEqual(len(decision["iterations"]), 2)
        for item in decision["iterations"]:
            origin = rows[item["origin"]]
            probes = [rows[i] for i in item["probes"]]
            a, b = ([origin] + probes if len(probes) == 1 else probes)
            slope = (b["stock_change_kg"] - a["stock_change_kg"]) / (b["delta_pa"] - a["delta_pa"])
            self.assertAlmostEqual(slope, item["sensitivity_kg_per_si"][0], delta=1e-10)
            expected = origin["delta_pa"] - origin["stock_change_kg"] / slope
            self.assertAlmostEqual(expected, rows[item["accepted"]]["delta_pa"], delta=1e-7)
        for row in rows:
            self.assertEqual(row["origin_sha256"], rows[0]["origin_sha256"])
            self.assertTrue(row["limits_ok"])
            self.assertLessEqual(row["max_balance_error_kg"], 1e-7)
            self.assertEqual(row["last_time_s"], 86400)
            if row["stage"] != "fine":
                self.assertEqual(row["frozen_prefix_sha256"], rows[0]["frozen_prefix_sha256"])
        candidate = rows[decision["candidate"]]
        self.assertEqual(rows[-2], dict(candidate, stage="confirmation"))
        self.assertLess(abs(candidate["stock_change_kg"]), 0.05)
        self.assertEqual(rows[-1]["stage"], "fine")
        self.assertEqual(rows[-1]["delta_pa"], candidate["delta_pa"])
        self.assertLessEqual(rows[-1]["max_step_after_freeze_s"], 37.5)
        self.assertLess(abs(rows[-1]["stock_change_kg"]), 1)

    def test_upstream_shortest_route_keeps_last_pipe_and_stops_at_cutoff(self):
        graph = {
            "sink": [("b", "slow", 7), ("a", "fast", 1)],
            "a": [("b", None, 0), ("sink", None, 0)],
            "b": [("c", "last", 3)],
            "c": [("d", "excluded", 2)],
        }
        self.assertEqual(corridor(graph, ["sink"], 4), ["fast", "last", "slow"])
        self.assertIn("excluded", corridor(graph, ["sink"], 4.1))

    def test_frozen_node_counts_at_threshold(self):
        a = {1: {"a": 6, "b": 7}, 2: {"a": 6, "b": 7}}
        b = {1: {"a": 6, "b": 7}, 2: {"a": 1, "b": 7}}
        result = gap(a, b)
        self.assertEqual((result["above_5_pa"], result["pairs"]), (1, 4))
        self.assertFalse(result["under_5_pa"])
        del b[2]["a"]
        with self.assertRaises(ValueError):
            gap(a, b)

    def test_only_final_pressure_can_change(self):
        bench = Bench.__new__(Bench)
        bench.schedules = {}
        bench.actions = [{"delta_pa": -2}, {"delta_pa": -3, "delta_kg_s": {}}]
        digest = bank.MANIFEST["1590"]["schedule"]
        bench.check_schedule(bench.actions, digest)
        program = [bench.actions[0], dict(bench.actions[-1], delta_pa=-1)]
        bench.check_schedule(program, "a"*64)
        for other, key in [(program, digest), (program, "b"*64),
                           ([{}, program[1]], "a"*64),
                           ([program[0], dict(program[1], delta_kg_s={"x": 1})], "a"*64)]:
            with self.assertRaises(ValueError):
                bench.check_schedule(other, key)

    def test_prefix_and_effective_spacing_are_observed(self):
        config = parameters(-3)
        self.assertEqual(config["fine_step_s"], config["max_step_s"]/2)
        day = dict(steps=[dict(t_s=t) for t in (FREEZE, FREEZE+60, FREEZE+75)],
                   origin_sha256="a"*64)
        row = dict(initial_mass_kg=10, stock_change_kg=-1, balance_kg=0,
                   gates=dict(limits_and_mass=True))
        first = observe(day, row, {})
        self.assertEqual(first["max_step_after_freeze_s"], 60)
        self.assertEqual(trajectory(dict(day, peak_rss_kib=12, elapsed_s=3)),
                         first["trajectory_sha256"])
        day["steps"][0]["q"] = 1
        self.assertNotEqual(observe(day, row, {})["frozen_prefix_sha256"],
                            first["frozen_prefix_sha256"])
        day["steps"].pop(0)
        with self.assertRaises(ValueError):
            observe(day, row, {})
