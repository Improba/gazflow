"""Check the independent reference, refusal paths and physical scoring."""
import gzip
import hashlib
import math
from pathlib import Path
import unittest

import score as s


class Holdout(unittest.TestCase):
    def setUp(self):
        self.tree = s.CASES["trees"]["star"]
        self.knots = s.CASES["nominations"]["swing"]
        self.ref = s.reference(self.tree, self.knots)

    def test_isolated_load_and_early_linepack(self):
        for tree in s.CASES["trees"].values():
            for knots in s.CASES["nominations"].values():
                ref = s.reference(tree, knots)
                y = math.pi*tree["ja"][1]**2/(4*s.C)
                for i, (observed, _) in enumerate(ref[:7*s.HZ+1]):
                    self.assertAlmostEqual(observed["a"], s.injection(knots, i/s.HZ)["a"]/y)
                    self.assertEqual(observed["sj.s"], 0)
                self.assertAlmostEqual(ref[3*s.HZ][1]-ref[0][1], knots[2][1])

    def test_first_reflection_at_star(self):
        # At 6 s only a's ramp at t = 2 has arrived at j.
        y = {e: math.pi*d*d/(4*s.C) for e, (_, d) in self.tree.items()}
        observed = self.ref[6*s.HZ][0]
        self.assertAlmostEqual(observed["j"], -1/sum(y.values()))
        self.assertAlmostEqual(observed["ja.j"], 1 + y["ja"]*observed["j"])
        self.assertAlmostEqual(observed["sj.j"], sum(observed[e+".j"] for e in ("ja", "jb", "jc")))

    def test_unresolved_crossing(self):
        values = [0]*113
        self.assertFalse(s.front(values, 1/16, 1, 0, 1)["pass"])
        values[24:27] = [1, 0, 1]
        hits = s.front(values, 1/16, 1, 0, 1)
        self.assertEqual(len(hits["crossings_s"][1]), 2)
        self.assertFalse(hits["pass"])

    def rows(self):
        rows = []
        for i, (signals, mass) in enumerate(self.ref[1:], 1):
            t = i/s.HZ
            loads = s.injection(self.knots, t)
            p = {n: s.P0+signals.get(n, 0) for n in "sjabc"}
            q = {e: [signals[e+"."+a], -loads[b] if b in loads else signals[e+"."+b]]
                 for e in self.tree for a, b in [e]}
            rows.append([t, p, q, mass, 0, 0])
        return rows

    def score(self, rows):
        return s.score_grid(self.tree, self.knots, self.ref, rows, 1/s.HZ)

    def test_synthetic_exact_and_failed_probes(self):
        rows = self.rows()
        self.assertEqual(self.score(rows)["failures"], [])
        rows[70][1]["b"] += 1e5
        rows[71][3] += .002
        self.assertEqual(self.score(rows)["failures"], ["b", "inventory"])

    def test_invalid_grid_balance_or_state(self):
        rows = self.rows()
        with self.assertRaises(ValueError):
            self.score(rows[:-1])
        for column, key, value in [(1, "b", math.nan), (2, "jb", [0, 100])]:
            rows = self.rows()
            rows[20][column][key] = value
            with self.assertRaises(ValueError):
                self.score(rows)
        with self.assertRaises(ValueError):
            s.evaluate([])
        with self.assertRaises(ValueError):
            s.evaluate(['H69 {"case":"star/pulse","dx":50,"dt":0.25,"rows":[]}']*2)

    def test_convergence_is_separate(self):
        grids = {g: {"common_si": {"p": g[0]*g[1]}} for g in s.GRIDS}
        self.assertFalse(any(s.compare(grids)["paired"].values()))
        grids[s.DIAGONAL[-1]]["common_si"]["p"] = 100
        self.assertIn(["p"], s.compare(grids)["paired"].values())

    def test_archived_cross_including_rejections(self):
        for name, digest in [
            ("trace.log.gz", "0dc598f9b09114d03861737fee8deebe5cc5d290d5d7a8caf1cd5cb686fb929a"),
            ("cases.json", "a2e3b359a96340543971b48c75402543243b4b89fb05b1c5da4c305e74909eda"),
        ]:
            self.assertEqual(hashlib.sha256(Path(__file__).with_name(name).read_bytes()).hexdigest(), digest)
        with gzip.open(Path(__file__).with_name("trace.log.gz"), "rt") as lines:
            report = s.evaluate("test replay ... " + line for line in lines)
        expected = {
            "cascade/swing": (0, 0, .004911, .001841),
            "cascade/pulse": (10, 8, .038634, .016058),
            "star/swing": (0, 0, .006607, .002649),
            "star/pulse": (9, 9, .037585, .015172),
        }
        self.assertEqual(expected.keys(), report.keys())
        for case, (first, last, mass, refined_mass) in expected.items():
            r = report[case]
            self.assertEqual(r["posterior"]["status"], "unresolved")
            self.assertFalse(r["analytical_pass"])
            self.assertEqual(r["convergence_pass"], case != "cascade/swing")
            self.assertEqual(r["followup"]["non_decreasing"], [])
            for f, n, m in [(r["grids"][str(s.DIAGONAL[-1])], first, mass),
                            (r["followup"], last, refined_mass)]:
                self.assertIn("inventory", f["failures"])
                self.assertEqual(len(f["failures"]), n+1)
                self.assertAlmostEqual(f["inventory_kg"], m, places=6)
                self.assertTrue(all(front["pass"] and not front["outside"] for front in f["fronts"]))
                peak = f["peak"]
                self.assertAlmostEqual(peak["error_kg"], peak["supply_kg"]+peak["other_kg"])
                self.assertLess(abs(peak["other_kg"]), abs(peak["supply_kg"]))

    def test_published_tables(self):
        with gzip.open(Path(__file__).with_name("trace.log.gz"), "rt") as lines:
            report = s.evaluate(lines)
        tables = [
            ["Tree and load", "Pressure (Pa)", "Flow (kg/s)", "Largest relative error", "Overshoot", "Inventory (kg)"],
            ["Tree and load", "Maximum pressure error at 50, 25, 12.5 m (Pa)",
             "Maximum flow error at 50, 25, 12.5 m (kg/s)"],
            ["Tree and load", "Space, Pa", "Space, kg/s", "Space, kg", "Time, Pa", "Time, kg/s", "Time, kg"],
            ["Tree and load", "Pressure (Pa)", "Flow (kg/s)", "Largest relative error", "Inventory (kg)"],
            ["Case and step (ms)", "Peak time (s)", "Signed error", "Integrated supply error",
             "Residual term", "Maximum absolute supply integral error", "Maximum absolute residual term",
             "Maximum absolute cumulative balance defect"],
        ]
        rows = [[header] for header in tables]

        def maximum(f, pressure, key="max_si"):
            return max(x for k, x in f[key].items() if ("." not in k) == pressure)

        for stage, dt in enumerate(["62.5", "31.25"]):
            for case in ["star/swing", "cascade/swing", "star/pulse", "cascade/pulse"]:
                name = case.replace("/", ", ").capitalize()
                r = report[case]
                diagonal = [r["grids"][str(g)] for g in s.DIAGONAL]
                f = r["followup"] if stage else diagonal[-1]
                row = [name, f"{maximum(f, True):.2f}", f"{maximum(f, False):.5f}",
                       f"{max(f['fraction'].values()):.2%}"]
                if not stage:
                    row.append(f"{max(f['overshoot'].values()):.2%}")
                    rows[1].append([name] + [
                        ", ".join(format(maximum(g, pressure, "common_si"), fmt) for g in diagonal)
                        for pressure, fmt in [(True, ".2f"), (False, ".5f")]])
                    rows[2].append([name] + [
                        format(r["posterior"][axis][measure]["control_max"], fmt)
                        for axis in ["space", "time"] for measure, fmt in
                        [("pressure_pa", ".2f"), ("flow_kg_s", ".5f"), ("linepack_kg", ".6f")]])
                rows[3*stage].append(row + [f"{f['inventory_kg']:.6f}"])
                p = f["peak"]
                rows[4].append([f"{name}, {dt}", str(p["time_s"])] + [
                    f"{x:.6f}" for x in [p["error_kg"], p["supply_kg"], p["other_kg"],
                                         f["max_supply_kg"], f["max_other_kg"]]
                ] + [f"{f['cumulative_kg']:.2e}"])
        doc = Path(__file__).with_name("README.md").read_text()
        self.assertIn("All quantities after time in the table are in kg.", doc)
        actual = [line for line in doc.splitlines() if line.startswith("|") and not line.startswith("|---")]
        self.assertEqual(actual, ["| " + " | ".join(row) + " |" for table in rows for row in table])
