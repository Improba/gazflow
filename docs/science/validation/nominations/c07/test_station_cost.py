"""Contrôles du lecteur, sans exécution du moteur ni résultat conservé."""
from copy import deepcopy
import os
from pathlib import Path
import unittest

import station_cost as sc


def synthetic():
    src = sc.fixture()
    cases = []
    for i, name in enumerate([*src["cases"], *sc.ADD]):
        problem = src["cases"].get(name, src["cases"]["nominal"])
        attempts, points, best = [], [], None
        for machine in sorted(set(src["choices"]) - set(problem["unavailable"])):
            point, cost = sc.reference(src, name, machine)
            points.append(dict(choice=machine, point=point))
            attempts.append(dict(origin="enumeration", choices=dict(machine=machine),
                                 status="verified" if cost else "not_found",
                                 objective_value=cost, reason=None if cost else sc.REJECTION))
            if cost is not None and (best is None or cost < best["cost"]):
                best = dict(choice=machine, cost=cost,
                            **{k: deepcopy(point[k]) for k in ("station", "boundaries", "fuel")})
        cases.append(dict(case=name, problem_sha256=f"{i:064x}",
                          objective=dict(kind="cost", electricity_per_kwh=0.05 if name in sc.ADD else 0,
                                         fuel_per_kwh=sc.ADD.get(name, 0)),
                          allowance="anchor_covers_fuel" if name in ("gaz-bas", "gaz-haut") else "fixed",
                          tolerance=dict(mass_kg_s=1e-8, pressure_pa=0.01, replay_relative=1e-6),
                          examined=len(points), remaining=False, empty=not points,
                          attempts=attempts, points=points, best=best))
    return dict(schema="gazflow-r09-cost/v1", fixture_sha256=sc.SHA, cases=cases)


def control():
    report = os.environ.get("R09_COST_REPORT")
    if not report:
        return synthetic()
    data = sc.load(Path(report).read_bytes())
    sc.audit(data)
    # Index the cheaper fixed charge first for the mutations below, only after the raw audit.
    for case in data["cases"]:
        case["points"].sort(key=lambda row: row["choice"])
        case["attempts"].sort(key=lambda row: row["choices"]["machine"])
    return data


class Reader(unittest.TestCase):
    def test_decisions(self):
        decisions = sc.audit(control())["decisions"]
        self.assertEqual([d["best"] for d in decisions], [
            "economique", "secours", None, None, "secours", "economique", "secours", "secours"])
        rows = [d["alternatives"] for d in decisions]
        self.assertEqual([r[k]["cost_per_hour"] for r in rows for k in r][:3], [12, 15, 15])
        self.assertAlmostEqual(rows[2]["secours"]["delivery_margin_pa"], -223861.935, delta=0.001)
        self.assertAlmostEqual(rows[4]["economique"]["delivery_margin_pa"], -629750.588, delta=0.001)
        self.assertAlmostEqual(rows[5]["economique"]["supply_kg_s"], 40.104534858529)
        self.assertAlmostEqual(rows[5]["economique"]["cost_per_hour"], 116.534859, places=5)
        self.assertAlmostEqual(rows[6]["economique"]["cost_per_hour"], 168.802288, places=5)
        self.assertAlmostEqual(rows[7]["secours"]["cost_per_hour"], 145.668573, places=5)

    def test_mutations(self):
        good = control()
        for path, replacement in [
            ("fixture_sha256", "0"*64),
            ("cases.0.problem_sha256", good["cases"][1]["problem_sha256"]),
            ("cases.0.case", "gaz-bas"), ("cases.1.examined", True),
            ("cases.0.remaining", True), ("cases.1.attempts", []),
            ("cases.0.points.0.choice", "secours"), ("cases.3.empty", False),
            ("cases.0.tolerance.pressure_pa", 0.010000000001),
            ("cases.0.points.0.point.boundaries.c.pressure_pa_abs", 4076138.09),
            ("cases.0.points.0.point.station.machines.0.shaft_power_w", 2613371.6),
            ("cases.1.points.0.point.pipe_kg_s", -40),
            ("cases.2.attempts.0.objective_value", 12),
            ("cases.2.points.0.point.violations", []), ("cases.2.best", good["cases"][0]["best"]),
            ("cases.4.points.0.point.violations.0.object", "b"),
            ("cases.4.points.0.point.violations.0.value_si", -223861.935),
            ("cases.5.objective.fuel_per_kwh", 0.03),
            ("cases.5.points.0.point.station.drives.0.net_calorific_value_j_kg", None),
            ("cases.5.points.0.point.boundaries.a.delivered_injection_kg_s", 40),
            ("cases.5.points.0.point.boundaries.c.delivered_injection_kg_s", -39.89546514147),
            ("cases.5.best.station.fuel_kg_s", 0), ("cases.5.best.cost", 12),
            ("cases.6.best.choice", "economique"), ("cases.7.allowance", "anchor_covers_fuel"),
            ("cases.7.points.0.point.violations.0.side", "min"),
        ]:
            with self.subTest(path=path):
                data = deepcopy(good)
                node = data
                *keys, field = path.split(".")
                for key in keys:
                    node = node[int(key) if key.isdigit() else key]
                node[field] = replacement
                with self.assertRaises(ValueError):
                    sc.audit(data)

    def test_json(self):
        for raw in ('{"a":1,"a":2}', 'NaN', '1e500'):
            with self.assertRaises(ValueError):
                sc.load(raw)


if __name__ == "__main__":
    unittest.main()
