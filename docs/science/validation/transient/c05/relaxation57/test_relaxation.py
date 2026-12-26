"""Témoins de couverture, garde des amorces et lecture des écarts publiés."""
from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from comparer import differences, extract
from rejouer import run

from controler import CODES, GRIDS, HERE, HOURS, LAWS, MANIFEST, compare, configuration, digest, fingerprint
from controler import common_trajectory, inspect_steps, plateaus, trend


def trace():
    steps = []
    for t in range(300, 86401, 300):
        step = dict(t_s=t, high_nodes=0, low_nodes=0, high_pipes=0, original_high_nodes=0,
                    closest_pa=[[1, "min", "n"]], controlValve_80=0, controlValve_86=0,
                    controlValve_91=0, p_source_7_pa=1, p_309_pa=1, p_677_pa=1,
                    min_pa=5, max_pa=5, max_parcels=2, total_parcels=3538)
        if t in HOURS:
            step["p"] = {"n": 5}
        steps.append(step)
    return dict(steps=steps, initial_mass_kg=10, report=dict(accepted=len(steps), last_s=86400),
                elapsed_s=25, peak_rss_kib=1000)


def inspect(day):
    return inspect_steps(day, 300, {"n": (4, 6)}, {"controlValve_80": (0, 1)}, True)


class Coverage(unittest.TestCase):
    def test_complete(self):
        hours, checks = inspect(trace())
        self.assertEqual(list(hours), HOURS)
        self.assertEqual(checks["flow_samples_checked"], 288)
        self.assertEqual(checks["hourly_nodes_checked"], 24)

    def test_incomplete_or_invalid(self):
        for alter in (
                lambda d: d["steps"].clear(),
                lambda d: d["steps"].pop(),
                lambda d: d["steps"][10].update(t_s=3000),
                lambda d: d["steps"][11]["p"].clear(),
                lambda d: d["steps"][12].update(max_parcels=1025),
                lambda d: d["steps"][13].update(closest_pa=[]),
                lambda d: d["steps"][14].update(t_s=4510),
                lambda d: d.update(refusal={})):
            day = trace()
            alter(day)
            with self.assertRaises(ValueError):
                inspect(day)

    def test_no_excursion_hidden_by_empty_flag_list(self):
        day = trace()
        day["steps"][4].update(controlValve_80=-1e-6, flow_violations_kg_s=[])
        day["steps"][11].update(p={"n": 8}, min_pa=8, max_pa=8)
        _, counts = inspect(day)
        self.assertEqual((counts["samples_outside_flow"], counts["hourly_outside"]), (1, 1))

    def test_configuration_locked(self):
        code = "2476"
        ref = dict(MANIFEST[code])
        ref["conditions"] = fingerprint({})
        doc = dict(conditions={}, adjustments=[], nomination=ref["nomination"],
                   stamp=dict(boundaries_sha256=ref["boundaries"], eos_evaluation="direct",
                              model_options=MANIFEST["model"]),
                   day=dict(solver=MANIFEST["solver"], schedule_sha256=ref["schedule"]))
        with patch.dict(MANIFEST, {code: ref}):
            configuration(doc, code, LAWS[0], 300)
            for alter in (
                    lambda d: d.update(adjustments=[{"new": 1}]),
                    lambda d: d["day"].update(shooting={}),
                    lambda d: d["day"]["solver"].update(composition_coupling="lagged"),
                    lambda d: d["day"].update(schedule_sha256="changed"),
                    lambda d: d["stamp"]["model_options"].update(pipe_storage=LAWS[1])):
                other = deepcopy(doc)
                alter(other)
                with self.assertRaises(ValueError):
                    configuration(other, code, LAWS[0], 300)


class Runner(unittest.TestCase):
    def test_strict_program_and_resume_after_interruption(self):
        def simulate(args, check, env):
            self.assertTrue(check)
            self.assertEqual(args[2], "nomination_hot_2476.scn")
            self.assertEqual(args[6:8], ["-", "jour-strict"])
            self.assertEqual(args[8].name, "2476act.json")
            self.assertEqual(env["PAS_MAX"], "300")
            doc = dict(nomination=MANIFEST["2476"]["nomination"])
            if env["STOCKAGE"] == LAWS[0]:
                doc.update(day=dict(refusal="test"))
            args[5].write_text(json.dumps(doc))

        with tempfile.TemporaryDirectory() as work, patch("rejouer.inputs"), patch(
                "rejouer.subprocess.run", side_effect=simulate) as called:
            out = Path(work) / "days"
            args = (HERE / "relaxation.patch", Path(work), Path(work), out, ["2476"], [300])
            for _ in range(2):
                with self.assertRaisesRegex(ValueError, "sortie incomplète"):
                    run(*args)
            self.assertEqual(called.call_count, 3)
            self.assertTrue((out / "j2476-300-isothermal.json").exists())
            self.assertFalse((out / "j2476-300-thermal_relaxation.json").exists())


class Comparison(unittest.TestCase):
    def test_incomplete_or_different_starts(self):
        before = dict(requested_codes=["1590"], inputs_sha256="same", grids_s=[300],
                      cases={"1590": dict(initial_sha256="a", days={
                          "j1590-300-isothermal.json": dict(status="incomplete")})})
        for alter, message in (
                (lambda r: r.update(grids_s=[150]), "campagnes"),
                (lambda r: r.update(inputs_sha256="other"), "manifestes"),
                (lambda r: r["cases"]["1590"].update(initial_sha256="b"), "état initial"),
                (lambda r: None, "incomplète")):
            after = deepcopy(before)
            alter(after)
            with self.assertRaisesRegex(ValueError, message):
                differences(before, after, HERE, HERE)

    def test_trace_changed_after_check(self):
        with tempfile.TemporaryDirectory() as work:
            folder, key = Path(work), "day.json"
            path = folder / key
            path.write_text(json.dumps(dict(day=trace())))
            case = dict(days={key: dict(status="complete", sha256=digest(path))})
            (_, hours), first = extract(folder, case, key)
            self.assertEqual(list(hours), HOURS)
            self.assertEqual(first, 300)
            path.write_text("{}")
            with self.assertRaisesRegex(ValueError, "trace modifiée"):
                extract(folder, case, key)


class Evidence(unittest.TestCase):
    def test_isolated_node_is_retained_and_can_change_the_decision(self):
        stock = dict(stock_change_kg=0)
        a = (stock, {t: {"n": t, "hold": 5} for t in HOURS})
        b = (stock, {t: {"n": t+2, "hold": 8} for t in HOURS})
        c = (stock, {t: {"n": t+3, "hold": 12} for t in HOURS})
        self.assertIsNone(trend([compare(a, b)]))
        self.assertEqual(trend([compare(a, b), compare(b, c)]),
                         dict(all_nodes_max_decreases=False, moving_rms_decreases=True))

    def test_only_observed_plateaus(self):
        observations = {3600*i: {"n": p} for i, p in enumerate([4, 5, 5.0001, 5, 7, 7], 1)}
        self.assertEqual(plateaus(observations, "n"), [[7200, 14400], [18000, 21600]])

    def test_compare_every_step_across_benchmark_versions(self):
        day = trace()
        old = deepcopy(day)
        old["elapsed_s"] += 1
        for step in old["steps"]:
            for key in ("min_pa", "max_pa", "max_parcels", "total_parcels"):
                del step[key]
        self.assertEqual(common_trajectory(day), common_trajectory(old))
        old["steps"][42]["controlValve_80"] += 1e-12
        self.assertNotEqual(common_trajectory(day), common_trajectory(old))

    def test_archived_days(self):
        result = json.loads((HERE / "archive25.json").read_text())
        self.assertFalse(result["gates_pass"])
        for case in result["cases"].values():
            self.assertEqual(len(case["days"]), 4)
            for row in case["days"].values():
                self.assertEqual(row["last_s"], 86400)
                self.assertEqual(row["hourly_nodes_checked"], 4197*24)
                self.assertEqual(row["flow_samples_checked"], 5*row["observed_steps"])
                self.assertTrue(row["gates"]["limits_and_mass"])
                self.assertFalse(row["gates"]["inventory_within_1kg"])
                self.assertIsNone(row["max_parcels_per_pipe"])
                if row.get("initial_difference_from_composition56_kg"):
                    self.assertNotIn("minus_composition56", row)
        fine = result["cases"]["2476"]["refinement"][LAWS[1]]
        self.assertIsNone(fine["trend"])
        pair = fine["pairs"]["300-150"]
        self.assertEqual(pair["all_nodes"]["node"], "innode_3133")
        self.assertAlmostEqual(pair["all_nodes"]["max_pa"], 383.850745, places=5)
        self.assertLess(pair["moving_nodes"]["max_pa"], 15)

    def test_replay_isothermal_anchor(self):
        result = json.loads((HERE / "resultats.json").read_text())
        case = result["cases"]["2476"]
        self.assertFalse(result["gates_pass"])
        row = case["days"]["j2476-300-isothermal.json"]
        self.assertTrue(row["same_common_trajectory_as_archive25"])
        self.assertTrue(row["gates"]["limits_and_mass"])
        self.assertEqual(row["last_s"], 86400)
        self.assertEqual((row["observed_steps"], row["max_parcels_per_pipe"]), (324, 174))
        self.assertEqual(case["refinement"][LAWS[0]]["trend"],
                         dict(all_nodes_max_decreases=False, moving_rms_decreases=True))
        thermal = case["days"]["j2476-300-thermal_relaxation.json"]
        self.assertTrue(thermal["same_common_trajectory_as_archive25"])
        self.assertEqual(thermal["initial_mass_kg"], row["initial_mass_kg"])
        self.assertEqual((thermal["observed_steps"], thermal["max_parcels_per_pipe"]), (316, 183))
        self.assertTrue(thermal["gates"]["limits_and_mass"])
        pair = case["relaxation_minus_isothermal"]["300"]
        self.assertAlmostEqual(pair["final_stock_difference_kg"], -1158.752675, places=5)
        self.assertEqual(pair["all_nodes"]["compared"], 4197*24)
        self.assertAlmostEqual(pair["all_nodes"]["max_pa"], 615.058427, places=5)

    def complete_campaign(self, file):
        data = json.loads((HERE / file).read_text())
        self.assertEqual(data["inputs_sha256"], digest(HERE / "entrees.json"))
        self.assertEqual(data["grids_s"], list(GRIDS))
        self.assertEqual(set(data["cases"]), set(CODES))
        self.assertFalse(data["gates_pass"])
        for code, case in data["cases"].items():
            self.assertEqual(len(case["days"]), 8)
            for grid in GRIDS:
                self.assertEqual(case["relaxation_minus_isothermal"][str(grid)]["all_nodes"]["compared"],
                                 4197 * 24)
                for law in LAWS:
                    row = case["days"][f"j{code}-{grid}-{law}.json"]
                    self.assertEqual((row["status"], row["last_s"]), ("complete", 86400))
                    self.assertEqual(row["stationary_checks"], 23284)
                    self.assertEqual(row["hourly_nodes_checked"], 4197 * 24)
                    self.assertEqual(row["flow_samples_checked"], 5 * row["observed_steps"])
                    self.assertLessEqual(row["recomputed_max_balance_kg"], 1e-7)
                    self.assertLessEqual(row["max_parcels_per_pipe"], 1024)
                    self.assertTrue(row["gates"]["limits_and_mass"])
                    if grid == 300:
                        self.assertFalse(row["gates"]["inventory_within_1kg"])
            for refinement in case["refinement"].values():
                pairs = refinement["pairs"]
                ordered = [pairs[f"{a}-{b}"] for a, b in zip(GRIDS, GRIDS[1:])]
                self.assertEqual(refinement["trend"], trend(ordered))
        return data

    def test_reference_includes_last_grid_and_isolated_counterexample(self):
        data = self.complete_campaign("resultats.json")
        for code, case in data["cases"].items():
            for law in LAWS:
                for grid in GRIDS[:2]:
                    row = case["days"][f"j{code}-{grid}-{law}.json"]
                    self.assertTrue(row["same_common_trajectory_as_archive25"])
                self.assertEqual(case["refinement"][law]["trend"], dict(
                    all_nodes_max_decreases=(code == "2476" and law == LAWS[1]),
                    moving_rms_decreases=True))
        pair = data["cases"]["1590"]["refinement"][LAWS[0]]["pairs"]["75-37.5"]
        self.assertGreater(pair["all_nodes"]["max_pa"], 42)
        self.assertLess(pair["moving_nodes"]["max_pa"], 4)

    def test_corrected_trajectories_are_paired_at_the_same_start_and_grid(self):
        baseline = self.complete_campaign("resultats.json")
        current = self.complete_campaign("corrige.json")
        report = json.loads((HERE / "comparaison.json").read_text())
        self.assertEqual(report["inputs_sha256"], current["inputs_sha256"])
        pairs = report["after_minus_before"]
        self.assertEqual(len(pairs), 16)
        for code in CODES:
            a, b = baseline["cases"][code], current["cases"][code]
            self.assertEqual(a["initial_sha256"], b["initial_sha256"])
            for law in LAWS:
                self.assertEqual(b["refinement"][law]["trend"], dict(
                    all_nodes_max_decreases=(code == "2476" and law == LAWS[0]),
                    moving_rms_decreases=True))
            for key, row in b["days"].items():
                delta = pairs[key]
                old = a["days"][key]
                self.assertEqual(delta["before_sha256"], old["sha256"])
                self.assertEqual(delta["after_sha256"], row["sha256"])
                self.assertEqual(delta["all_nodes"]["compared"], 4197 * 24)
                self.assertLessEqual(delta["moving_nodes"]["max_pa"], delta["all_nodes"]["max_pa"])
                self.assertEqual(delta["final_stock_difference_kg"],
                                 row["stock_change_kg"] - old["stock_change_kg"])
                if "-300-" in key:
                    self.assertLess(delta["first_step_before_s"], 300)
                    self.assertEqual(delta["first_step_after_s"], 300)
        worst = max(pairs.values(), key=lambda p: p["all_nodes"]["max_pa"])
        self.assertAlmostEqual(worst["all_nodes"]["max_pa"], 386.41585, places=5)
        self.assertEqual(worst["all_nodes"]["node"], "innode_3133")
        self.assertLess(worst["moving_nodes"]["max_pa"], 6)

    def test_initial_difference(self):
        case = json.loads((HERE / "amorce1590.json").read_text())
        self.assertGreater(case["transient_opening_difference_kg"], 769)
        self.assertAlmostEqual(case["stationary_volume_times_density_difference_kg"],
                               case["transient_opening_difference_kg"], places=6)
        for row in case["largest"][:2]:
            self.assertEqual(row["flows_kg_s"], [0, 0])


if __name__ == "__main__":
    unittest.main()
