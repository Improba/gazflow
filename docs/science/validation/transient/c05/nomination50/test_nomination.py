"""Contrôles de la sélection, des refus et des verdicts sans archive locale."""
from hashlib import sha256
import json
import unittest
import xml.etree.ElementTree as ET

from figure import render
from audit50 import HERE, check_flows
from continuation import DEN, interpolate, nodes, LIMIT
from pression import GRID


def read(name):
    return json.loads((HERE / name).read_text())


class TestNomination(unittest.TestCase):
    def test_selection(self):
        for name, digest in (
            ("protocole.md", "820a3361c47b7e1da38e0b7d831450466defb287cd14021e450516133f389d32"),
            ("selection.json", "7376eb5583fb15108156c8408505040c277dc8f6b240f265b2397e39b291f4ea")
        ):
            self.assertEqual(sha256((HERE / name).read_bytes()).hexdigest(), digest)
        choice = read("selection.json")
        n = choice["distinct_from_reference"]
        self.assertEqual(n, 451)
        self.assertEqual([c["rank"] for c in choice["choices"]], [1, 1+n//2, n])

    def test_last_is_the_original_file(self):
        template = b'<root><scenario><node id="s"><flow unit="1000m_cube_per_hour" value="%d"/></node></scenario></root>'
        start, end = template % -3, template % 5
        middle = interpolate(start, end, DEN//2)
        self.assertEqual(nodes(ET.fromstring(middle))["s"].get("value"), "1")
        self.assertEqual(interpolate(start, end, DEN), end)
        with self.assertRaises(ValueError):
            interpolate(start, end.replace(b'id="s"', b'id="t"'), 1)
        with self.assertRaises(ValueError):
            interpolate(start, end, DEN+1)

    def test_inverted_exit_and_anchor(self):
        xml = '<source><normDensity unit="kg_per_m_cube" value="0.8"/></source>'
        network = {"source_11": ET.fromstring(xml), "sink": ET.fromstring("<sink/>")}
        c = dict(mass_injection_kg_s={}, normal_volume_flow={"sink": dict(value=4)})
        flows = {"source_11": 5, "sink": -4}
        check_flows(network, flows, c, {"source_11": 4})
        with self.assertRaises(ValueError):
            check_flows(network, flows, c, {"source_11": 5})
        c["mass_injection_kg_s"]["source_11"] = 4
        with self.assertRaises(ValueError):
            check_flows(network, flows, c, {"source_11": 4})

    def test_trace_and_refusals(self):
        data = read("resultats.json")
        self.assertEqual({k for k, v in data.items() if v["accepted"]}, {"2476"})
        for code, count in (("1590", 6), ("0685", 2), ("2596", 19)):
            row = data[code]
            self.assertEqual(row["failure"]["status"], "ill_posed")
            current, delta = 0, DEN//8
            self.assertLessEqual(len(row["continuation"]), LIMIT)
            for target, reason in row["continuation"]:
                self.assertEqual(target, min(current+delta, DEN))
                if reason == "converged":
                    current = target
                    delta *= 2
                else:
                    delta = (target-current)//2
            self.assertEqual(current, DEN)
            self.assertEqual(len(row["adjusted"]), count)
            for v in row["adjusted"]:
                self.assertGreater((v["observed"]-v["before"])*v["direction"],
                                   1 if "pressure" in v["path"] else 1e-8)
            self.assertEqual("service_refusal" in row,
                             abs(row["source_11_error_kg_s"]) > row["tolerance_kg_s"])
            self.assertTrue(row["original"])
            self.assertEqual(row["changed_groups"], 85)

    def test_pressure_grid(self):
        rows = read("pression.json")
        self.assertEqual([(r["code"], r["delta_pa"]) for r in rows],
                         [(k, v) for k, values in GRID.items() for v in values])
        for r in rows:
            self.assertEqual(r["accepted"], not (r.get("refusal") or r["adjusted"]
                                                 or r["technical"] or r["stations"]))
        selected, = [r for r in rows if "day" in r]
        self.assertEqual(selected, min((r for r in rows if r["accepted"]),
                                       key=lambda x: abs(x["delta_pa"])))
        self.assertEqual((selected["code"], selected["delta_pa"]), ("1590", -15000))

    def test_inventory_and_pressure(self):
        day = next(row["day"] for row in read("pression.json") if "day" in row)
        self.assertTrue(day["completed"])
        self.assertEqual(day["observed_steps"], 320)
        self.assertEqual(day["steps_outside_pressure"], 0)
        self.assertEqual(day["original_high_nodes"], [38, 38])
        self.assertEqual(day["original_below_minimum_1"], day["observed_steps"])
        self.assertEqual(day["hours"], list(range(1, 25)))
        self.assertAlmostEqual(day["hours_trace"][-1][-1] - day["cumulative_boundary_kg"],
                               day["recomputed_final_balance_kg"], delta=1e-12)
        self.assertGreater(abs(day["recomputed_final_balance_kg"]), 1e-7)
        self.assertGreater(abs(day["final_balance_kg"]), 1e-7)
        self.assertFalse(day["study_pass"])
        self.assertEqual((HERE / "pression.svg").read_text(), render())

    def test_strict_day_and_proposal(self):
        from precision import tuned
        result = read("precision.json")
        strict = result["strict"]
        previous = next(r["day"] for r in read("pression.json") if "day" in r)
        self.assertEqual(strict["schedule"], previous["schedule"])
        self.assertEqual(strict["initial_mass_kg"], previous["initial_mass_kg"])
        for run in (strict, result["adjusted"]):
            self.assertTrue(run["study_pass"])
            self.assertEqual(run["hours"], list(range(1, 25)))
            self.assertEqual(run["solver"]["relative_tolerance"], 2e-13)
            self.assertEqual(run["solver"]["continuity_tolerance"], 1e-14)
            self.assertEqual(run["original_below_minimum_1"], run["observed_steps"])
            self.assertEqual(run["original_high_nodes"], [38, 38])
            self.assertLessEqual(run["recomputed_max_balance_kg"], 1e-7)
            self.assertEqual(run["steps_outside_pressure"], 0)
        self.assertNotEqual(strict["schedule"], result["adjusted"]["schedule"])
        self.assertEqual(strict["hours_trace"][:-1], result["adjusted"]["hours_trace"][:-1])
        commands = tuned({"day": {"shooting": result["shooting"]}})
        self.assertEqual(commands[-1]["delta_pa"], result["final_delta_pa"])
        self.assertLess(abs(result["adjusted"]["stock_change_kg"]), 1.)
        with self.assertRaises(ValueError):
            tuned({"day": {"shooting": {"trials": [{"difference_kg": 1000.}]}}})
