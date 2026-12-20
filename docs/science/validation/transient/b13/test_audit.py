import unittest

from audit import GRID, M, P, Q, TUBE_STEPS, compare, demand, timeline, tube
from run_d14 import settings


def fixture():
    network = {"nodes": [dict(id="a", kind="entry", elevation_m=0),
                         dict(id="b", kind="exit", elevation_m=0)],
               "edges": [{"kind": "pipe", "id": "line", "from": "a", "to": "b",
                          "length_m": 500, "diameter_m": .8, "roughness_m": 0}]}
    knots = [dict(time_s=t, transition="linear" if t else "hold",
                  conditions={P: {"a": 3e6}, "mass_injection_kg_s": {"b": -demand(t)}})
             for t in [0] + GRID["tube"]]
    data = dict(network=network, schedule=dict(knots=knots), runs=[])
    for name, dt in TUBE_STEPS.items():
        adaptive = dt == 5
        control = dict(adaptive=adaptive, max_seconds=dt, min_seconds=.05,
                       relative_tolerance=.0001, max_step_ratio=2,
                       absolute_density_kg_m3=1e-6, absolute_flow_kg_s=1e-6, absolute_temperature_k=.001)
        if name == "embedded":
            control["error_estimator"] = name
        points = list(map(str, range(51)))
        n = int(120 / dt)
        samples = [{"time_s": t, P: dict.fromkeys(points, 3e6), Q: dict.fromkeys(points, demand(t)),
                    M: 5000} for t in GRID["tube"]]
        steps = [dict(time_s=i * dt, integrator="tr_bdf2", cumulative_balance_kg=0,
                      normalized_error=.2 if adaptive else None) for i in range(1, n + 1)]
        stages = 6 * n if name == "default" else 2 * n + 4 * (name == "embedded")
        data["runs"].append(dict(name=name, control=control, steps=steps, duration_ms=1,
                               detail=dict(samples=samples, accepted_steps=n, rejected_steps=0,
                                           implicit_stages=stages, restart_euler_steps=0,
                                           step_reductions=[])))
    return data


class Audit(unittest.TestCase):
    def setUp(self):
        self.data = fixture()
        self.candidate = self.data["runs"][1]
        self.sample = self.candidate["detail"]["samples"][3]

    def test_refined_mesh_keeps_thresholds_and_rejects_mislabeled_runs(self):
        with self.assertRaises(ValueError):
            tube(self.data, refined=True)
        self.data["cells"] = 200
        with self.assertRaises(ValueError):
            tube(self.data, refined=True)
        for run in self.data["runs"]:
            run["control"]["min_seconds"] /= 4
            if not run["control"]["adaptive"]:
                run["control"]["max_seconds"] /= 4
                dt = run["control"]["max_seconds"]
                run["steps"] = [dict(run["steps"][0], time_s=i * dt)
                                for i in range(1, int(120 / dt)+1)]
                run["detail"]["accepted_steps"] *= 4
                run["detail"]["implicit_stages"] *= 4
            for sample in run["detail"]["samples"]:
                sample[P] = dict.fromkeys(map(str, range(201)), 3e6)
                sample[Q] = dict.fromkeys(map(str, range(201)), demand(sample["time_s"]))
        self.assertTrue(tube(self.data, refined=True)["passed"])
        self.sample[P]["198"] += 50.01
        self.assertFalse(tube(self.data, refined=True)["passed"])

    def test_interior_maximum_at_limit_then_over(self):
        self.sample[P]["16"] += 50
        self.assertTrue(tube(self.data)["passed"])
        self.sample[P]["16"] += .001
        report = tube(self.data)
        self.assertFalse(report["passed"])
        self.assertTrue(report["versus_fine"]["default"]["passed"])
        maximum = report["versus_fine"]["embedded"]["maxima"][P]
        self.assertEqual((maximum["point"], maximum["time_s"]), ("16", 40))

    def test_flow_zero_has_absolute_threshold(self):
        self.candidate["detail"]["samples"][6][Q]["15"] = .051
        self.assertFalse(tube(self.data)["passed"])

    def test_reference_disagreement_blocks_both(self):
        self.data["runs"][2]["detail"]["samples"][-1][M] += .026
        report = tube(self.data)
        self.assertFalse(report["reference_adequate"])
        self.assertTrue(report["direct"]["within"])
        self.assertFalse(report["passed"])

    def test_broken_estimator_keeps_prefix_separate(self):
        self.candidate.pop("detail")
        self.candidate.update(error="interrupted", steps=self.candidate["steps"][:3])
        report = tube(self.data)
        self.assertEqual(report["metrics"]["embedded"]["last_s"], 15)
        self.assertFalse(report["passed"])
        self.assertTrue(report["versus_fine"]["default"]["passed"])

    def test_transient_balance_maximum_blocks_pass(self):
        self.candidate["steps"][2]["cumulative_balance_kg"] = -1.01e-6
        self.assertFalse(tube(self.data)["passed"])

    def test_missing_time_point_order_or_condition(self):
        for mutate in (
            lambda r: r["steps"].pop(1),
            lambda r: r["detail"]["samples"].reverse(),
            lambda r: r["detail"]["samples"][2][P].pop("9"),
            lambda r: r["detail"]["samples"][2].update(linepack_kg=float("nan")),
            lambda r: r["detail"]["samples"][-1][Q].update({"0": 1}),
            lambda r: r["control"].pop("error_estimator"),
            lambda r: r["steps"][2].update(normalized_error=1.1),
            lambda r: r["detail"].update(implicit_stages=1),
            lambda r: r["detail"].update(implicit_stages=6 * len(r["steps"])),
        ):
            data = fixture()
            mutate(data["runs"][1])
            with self.assertRaises(ValueError):
                tube(data)

    def test_wide_steps_need_an_explicit_ceiling_and_keep_fine_reference(self):
        for arm in ("embedded", "default"):
            steps = [{"time_s": t} for t in GRID["d14"]]
            with self.assertRaises(ValueError):
                timeline("d14", arm, steps)
            timeline("d14", arm, steps, adaptive_max=3600)
            self.assertEqual(settings(arm, 2, 3600)["GAZFLOW_D14_MAX_STEP"], "3600")
        for arm in ("coarse", "fine"):
            self.assertEqual(settings(arm, 2, 3600), settings(arm, 2))
            with self.assertRaises(ValueError):
                timeline("d14", arm, steps, adaptive_max=3600)
        with self.assertRaises(ValueError):
            settings("default", 2, 4000)

    def test_d14_configuration_and_hourly_grid(self):
        self.assertNotIn("GAZFLOW_D14_ESTIMATOR", settings("default", 4))
        self.assertEqual(settings("embedded", 4)["GAZFLOW_D14_ESTIMATOR"], "embedded")
        self.assertEqual(settings("fine", 4)["GAZFLOW_D14_ADAPTIVE"], "0")
        steps = [dict(time_s=t) for t in range(75, 86401, 75)]
        timeline("d14", "fine", steps)
        steps[0]["time_s"] = 74
        with self.assertRaises(ValueError):
            timeline("d14", "fine", steps)

    def test_d14_different_element_identity(self):
        probes = {name: [{"time_s": t, P: dict.fromkeys(range(135), 3e6),
                          Q: dict.fromkeys(range(170), 1), M: 2000} for t in GRID["d14"]]
                  for name in TUBE_STEPS}
        stats = {name: {"absolute_balance_kg": 0} for name in probes}
        self.assertTrue(compare("d14", probes, stats)["passed"])
        q = probes["fine"][3][Q]
        q[900] = q.pop(0)
        with self.assertRaises(ValueError):
            compare("d14", probes, stats)


class Switches(unittest.TestCase):
    def test_interruption_is_never_complete(self):
        from switches import CASES, ESTIMATORS, audit

        trials = [dict(name=name, estimator=method, adaptive=True, cell_m=dx, max_step_s=dt,
                       length_m=10000, observations=[], summary=dict(status="interrupted", error="x"))
                  for name, (dx, dt, _) in CASES.items() for method in ESTIMATORS]
        report = audit(trials)
        self.assertFalse(any(row["complete"] for row in report.values()))
        with self.assertRaises(ValueError):
            audit(trials[:-1])
        trials[1]["summary"] = dict(status="complete", accepted=0)
        with self.assertRaises(ValueError):
            audit(trials)
