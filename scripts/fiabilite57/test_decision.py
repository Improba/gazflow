import hashlib
import json
from pathlib import Path
import unittest

from decision import campaign, encode, unique


ROOT = Path(__file__).resolve().parents[2]


class DecisionTest(unittest.TestCase):
    def setUp(self):
        plan = ROOT / "docs/science/validation/planning/fiabilite57/plan.json"
        self.spec = json.loads(plan.read_bytes())
        self.spec.update(limit_pa_abs=4200000, sensor_pa=0, max_seconds=[10, 5, 2.5],
                         max_cell_length_m=[700],
                         temperature_k=[288.15, 283.15], pipe_storage=["isothermal"])
        self.study = json.loads((plan.parent / self.spec["study"]).read_bytes())
        self.study["request"].update(duration_s=60, output_times_s=[60])
        self.values = {10: 4251000, 5: 4235000, 2.5: 4231000}
        self.modify = lambda result: None

    def solve(self, src):
        req = src["request"]
        grid = req["solver_options"]["step_control"]
        dt = grid["max_seconds"]
        temp = req["closure"]["temperature_k"]
        law = req["model_options"]["pipe_storage"]
        dx = req["closure"]["max_cell_length_m"]
        p = self.values[dt] - (35000 if temp == 283.15 else 0)
        if law == "thermal_relaxation":
            p += 5000 if temp == 288.15 else -7000
        p += {700: 0, 1400: 1000, 2800: 3000}[dx]
        n = int(req["duration_s"] / dt)
        samples = [dict(time_s=i * dt, compressor_stations={}, pressure_pa_abs={"exit01": p}) for i in range(1, n+1)]
        stamp = dict(network_sha256=src["network_sha256"], version="test",
                     model_options=dict(pipe_storage=law), solver_options=dict(step_control=grid),
                     boundaries_sha256="b" * 64)
        result = dict(units=dict(pressure="Pa", pressure_basis="absolute"),
                      status="converged", calendar_origin=req["calendar_origin"],
                      model_stamp=stamp, mesh=dict(max_cell_length_m=dx),
                      output_mode=req["output_mode"], accepted_step_count=n,
                      last_accepted_time_s=req["duration_s"], accepted_steps=samples)
        self.modify(result)
        return dict(schema_version="gazflow-calculation-result/v1", kind="transient",
                    network_sha256=src["network_sha256"], network_id=req["network_id"],
                    result=result)

    def evaluate(self):
        return campaign(self.spec, self.study, self.solve)

    def test_decision_is_uncertain_despite_nominal_margin(self):
        r = self.evaluate()
        self.assertEqual(r["decision"], "uncertain")
        self.assertEqual((r["nominal_margin_pa"], r["temperature_effect_pa"]), (31000, 35000))
        self.assertEqual((r["lower_pa"], r["upper_pa"]), (-8000, 35000))
        self.assertEqual((r["lower_case"], r["upper_case"]), (1, 0))
        self.assertFalse(r["space_checked"])
        self.assertEqual(self.study["request"]["output_mode"], "requested")

    def test_factorial_interaction_and_two_independent_axes(self):
        self.spec.update(pipe_storage=["isothermal", "thermal_relaxation"],
                         max_cell_length_m=[2800, 1400, 700], sensor_pa=500)
        r = self.evaluate()
        self.assertTrue(r["space_checked"])
        self.assertEqual(r["storage_effect_pa"], 5000)
        self.assertEqual(r["lower_case"], 3)
        self.assertEqual(r["lower_pa"], -16500)
        self.assertEqual(len(r["cases"][3]["grids"]), 5)

    def test_sign_threshold_and_sensor(self):
        for side, bound, expected in (("min", 4192000, "satisfied"),
                                      ("max", 4190000, "violated"),
                                      ("min", 4236000, "violated"),
                                      ("max", 4235000, "satisfied")):
            with self.subTest(side=side, bound=bound):
                self.spec.update(side=side, limit_pa_abs=bound)
                self.assertEqual(self.evaluate()["decision"], expected)
        self.spec.update(sensor_pa=1)
        self.assertEqual(self.evaluate()["decision"], "uncertain")

    def test_midcourse_extreme(self):
        def modify(result):
            result["accepted_steps"][2]["pressure_pa_abs"]["exit01"] = 4100000
        self.modify = modify
        r = self.evaluate()
        self.assertEqual(r["decision"], "violated")
        self.assertEqual(r["cases"][0]["time_s"], 7.5)

    def test_keep_hydraulic_knots_and_require_all_positive_dates(self):
        req = self.study["request"]
        req.update(output_times_s=[0, 17, 60])
        self.assertEqual(self.evaluate()["decision"], "insufficient")

        def solve(source):
            self.assertEqual(source["request"]["output_times_s"], [0, 17, 60])
            response = self.solve(source)
            result = response["result"]
            steps = result["accepted_steps"]
            steps.append(dict(time_s=17, compressor_stations={}, pressure_pa_abs={"exit01": 4000000}))
            steps.sort(key=lambda s: s["time_s"])
            result["accepted_step_count"] += 1
            return response

        report = campaign(self.spec, self.study, solve)
        self.assertEqual(report["decision"], "violated")
        self.assertEqual(report["cases"][0]["time_s"], 17)
        for invalid in ([61], [10, 10], [-1], [True]):
            req.update(output_times_s=invalid)
            with self.assertRaisesRegex(ValueError, "dates de restitution|nombre fini requis"):
                self.evaluate()

    def test_different_boundaries_and_station_modes(self):
        self.spec.update(temperature_k=[288.15])
        self.assertEqual(self.evaluate()["decision"], "satisfied")

        def switch(result):
            for step in result["accepted_steps"]:
                law = "bypass_closed" if step["time_s"] == 10 else "bypass_pressure"
                step["compressor_stations"] = {"A": dict(active_equation=law)}

        def regime(result):
            eq = "setpoint" if len(result["accepted_steps"]) == 12 else "maximum_power"
            for step in result["accepted_steps"]:
                step["compressor_stations"] = {"A": dict(active_equation=eq)}

        for change in (switch, regime, lambda r: r["model_stamp"].update(
                boundaries_sha256=str(len(r["accepted_steps"])).zfill(64))):
            self.modify = change
            self.assertEqual(self.evaluate()["decision"], "insufficient")

    def test_event_history_and_delayed_action(self):
        self.spec.update(temperature_k=[288.15])
        self.study["request"]["conditional_events"] = [
            dict(id="A", time_tolerance_s=10, delay_s=40)]

        def fired(result):
            result.update(conditional_monitoring=dict(status="sampled", unresolved_intervals=[]))
            dt = result["accepted_steps"][0]["time_s"]
            result["events"] = [dict(event_id="A", bracket_start_s=20-dt, trigger_time_s=20,
                                     action_time_s=60, tolerance_met=True)]
            return result["events"]

        self.modify = fired
        self.assertEqual(self.evaluate()["decision"], "satisfied")
        for change in (lambda events: events.clear(),
                       lambda events: events[0].update(tolerance_met=False),
                       lambda events: events[0].update(bracket_start_s=25, trigger_time_s=30,
                                                      action_time_s=70),
                       lambda events: events[0].update(bracket_start_s=10, trigger_time_s=15,
                                                      action_time_s=55)):
            def altered(result):
                events = fired(result)
                if len(result["accepted_steps"]) == 12:
                    change(events)
            self.modify = altered
            self.assertEqual(self.evaluate()["decision"], "insufficient")

    def test_boundary_hash_depends_on_temperature_and_mesh_but_not_storage(self):
        self.spec.update(max_cell_length_m=[2800, 1400, 700],
                         pipe_storage=["isothermal", "thermal_relaxation"])

        def solve(source):
            response = self.solve(source)
            stamp = response["result"]["model_stamp"]
            stamp["boundaries_sha256"] = hashlib.sha256(encode(source["request"]["closure"])).hexdigest()
            return response

        good = campaign(self.spec, self.study, solve)
        self.assertEqual(good["failures"], [])

        def changed(source):
            response = solve(source)
            if source["request"]["model_options"]["pipe_storage"] == "thermal_relaxation":
                response["result"]["model_stamp"]["boundaries_sha256"] = "a" * 64
            return response

        self.assertEqual(campaign(self.spec, self.study, changed)["decision"], "insufficient")

    def test_rejects_bad_schema_unit_and_missing_coverage(self):
        for mutate in [
                lambda r: r["units"].update(pressure="bar"),
                lambda r: r["units"].update(pressure_basis="relative"),
                lambda r: r.update(status="not_converged"),
                lambda r: r.update(calendar_origin=None),
                lambda r: r.update(conditional_monitoring=dict(status="unresolved")),
                lambda r: r["accepted_steps"][1].update(
                    compressor_stations={"A": dict(active_equation="below_suction")}),
                lambda r: r.update(step_reductions=[{}]),
                lambda r: r.update(output_mode="requested"),
                lambda r: r["model_stamp"].update(network_sha256="a" * 64),
                lambda r: r.update(last_accepted_time_s=59),
                lambda r: r["accepted_steps"].pop(),
                lambda r: r["accepted_steps"][1].update(time_s=r["accepted_steps"][0]["time_s"]),
                lambda r: r["accepted_steps"][1].update(pressure_pa_abs={}),
                lambda r: r["accepted_steps"][0]["pressure_pa_abs"].update(exit01=float("nan"))]:
            with self.subTest(mutate=mutate):
                self.modify = mutate
                r = self.evaluate()
                self.assertEqual(r["decision"], "insufficient")
                self.assertEqual(len(r["failures"]), 6)
                self.assertNotIn("lower_pa", r)

    def test_failed_computation_retained(self):
        def solve(study):
            if study["request"]["closure"]["temperature_k"] == 283.15:
                raise ValueError("refus")
            return self.solve(study)
        r = campaign(self.spec, self.study, solve)
        self.assertEqual(r["decision"], "insufficient")
        self.assertEqual([x["case"] for x in r["failures"]], [1, 1, 1])
        self.assertIn("pressure_pa_abs", r["cases"][0])

    def test_grid_contraction(self):
        for coarse in (4233000, 4235000, 4236000):
            self.values[10] = coarse
            self.assertEqual(self.evaluate()["decision"], "insufficient")

    def test_published_runs(self):
        folder = ROOT / "docs/science/validation/planning/fiabilite57"
        load = lambda file: json.loads((folder / f"{file}.json").read_bytes(),
                                      object_pairs_hook=unique)
        study = load("study")
        joint, subset = load("decision"), load("decision-relaxation")
        for r, plan in ((joint, "plan"), (subset, "relaxation")):
            self.assertEqual(r["spec"], load(plan))
            self.assertEqual(r["study_sha256"], hashlib.sha256(encode(study)).hexdigest())
            self.assertEqual(r["network_sha256"], study["network_sha256"])
            self.assertTrue(all(len(c["grids"]) == 5 for c in r["cases"]))
            # Recover the exact requests, including mandatory hydraulic output knots.
            hashes = []
            def capture(source):
                hashes.append(hashlib.sha256(encode(source)).hexdigest())
                raise ValueError("aucun moteur requis pour contrôler les empreintes")
            campaign(r["spec"], study, capture)
            self.assertEqual(hashes, [g["input_sha256"] for c in r["cases"] for g in c["grids"]])
            for case in r["cases"]:
                for point in case["grids"]:
                    self.assertEqual(point["events"], [])
                    self.assertEqual(sorted(point["station_equations"].values()), ["bypass_pressure"] * 2)
        self.assertEqual(joint["decision"], "insufficient")
        self.assertEqual([x["case"] for x in joint["failures"]], [1, 3, 5])
        self.assertEqual(subset["decision"], "satisfied")
        self.assertEqual(len(subset["cases"]), 3)
        for full, sub in zip(joint["cases"][::2], subset["cases"], strict=True):
            self.assertEqual(full["grids"], sub["grids"])
            g = sub["grids"]
            p = [v["pressure_pa_abs"] for v in g]
            self.assertEqual([v["steps"] for v in g], [30, 60, 120, 120, 120])
            self.assertAlmostEqual(sub["margin_pa"], p[2] - subset["spec"]["limit_pa_abs"])
            width = abs(p[2] - p[1]) + abs(p[2] - p[4]) + subset["spec"]["sensor_pa"]
            self.assertAlmostEqual(sub["margin_pa"] - width, sub["lower_pa"])
            self.assertAlmostEqual(sub["margin_pa"] + width, sub["upper_pa"])
        self.assertAlmostEqual(subset["lower_pa"], 12231.05, places=2)
        self.assertAlmostEqual(subset["upper_pa"], 14501.59, places=2)

    def test_bad_plan(self):
        for change in (dict(sensor_pa=-1), dict(sensor_pa=True), dict(max_seconds=[10, 5, 5]),
                       dict(max_cell_length_m=[]), dict(temperature_k=[287, 287]),
                       dict(limit_bar=42), dict(pipe_storage=["unknown"])):
            with self.assertRaises(ValueError):
                campaign({**self.spec, **change}, self.study, self.solve)
        with self.assertRaises(ValueError):
            json.loads('{"node":"a","node":"b"}', object_pairs_hook=unique)


if __name__ == "__main__":
    unittest.main()
