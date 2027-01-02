"""Test the graph recurrence independently of the archived solver run."""
import hashlib
import json
import math
import unittest

import acoustics
import loop


class GraphReference(unittest.TestCase):
    def test_junction_retains_the_small_unbalanced_wave(self):
        # Equal travel times and areas. The two large incident waves
        # cancel, leaving twice the small load divided by four admittances.
        tiny = 2.0**-60
        pipes = [(n, n, "j", 400, 1) for n in "abcs"]
        loads = [{}, {"a": 1., "b": tiny, "c": -1.}, {}]
        expected = 2*tiny / (4 * math.pi / 1600)
        for order in (pipes, [pipes[i] for i in [0, 2, 1, 3]]):
            samples = list(acoustics.solve(order, {"s"}, loads, hz=1, c=400, p0=3e6))
            self.assertAlmostEqual(samples[2][0]["j"] / expected, 1., places=14)

    def test_one_tick_parallel_pipes_and_multiple_pressure_ports(self):
        # Both remote ends reflect the incident wave with opposite pressure.
        # The second port is oriented towards the injection.
        pipes = [("a", "tap-1", "supply-A", 400, 1), ("b", "supply-B", "tap-1", 400, 1)]
        for order in (pipes, pipes[::-1]):
            rows = list(acoustics.solve(order, {"supply-A", "supply-B"},
                                         [{}, {"tap-1": 1}, {}, {}], hz=1, c=400, p0=3e6))
            y = math.pi/(4*400)
            self.assertAlmostEqual(rows[1][0]["tap-1"], 1/(2*y))
            self.assertAlmostEqual(rows[2][1]["a", "supply-A"], 1.)
            self.assertAlmostEqual(rows[2][1]["b", "supply-B"], -1.)
            self.assertAlmostEqual(rows[3][0]["tap-1"], -1/y)
            self.assertAlmostEqual(rows[2][2]-rows[0][2], 0.)

    def test_invalid_graph_or_source(self):
        line = ("pipe", "s", "demand", 400, 1)
        for pipes, loads in (([line, line], [{}]), ([line], [{"demand": 1}]),
                             ([line], [{}, {"s": 2}]), ([line], [{}, {"other": 2}]),
                             ([("p", "s", "demand", 401, 1)], [{}])):
            with self.assertRaises(ValueError):
                list(acoustics.solve(pipes, {"s"}, loads, hz=1, c=400, p0=3e6))

    def test_loop_trajectory_and_fixed_verdict(self):
        source = (loop.HERE / "loop75.json").read_bytes()
        self.assertEqual(hashlib.sha256(source).hexdigest(),
                         "4d59f5a4cee5fabf0152c1996a895360e728ac1e7f9ce4f752496db0b13394f4")
        data = json.loads(source)
        archive = (loop.HERE / "loop75.txt").read_bytes()
        self.assertEqual(hashlib.sha256(archive).hexdigest(),
                         "5941fb1308ceac85665a58efc32c26075da9d69a124622d6c5ccf0c5ef9e773d")
        scaled = [line for line in archive.splitlines() if b"scale: true } 1e-8 " in line]
        self.assertEqual(len(scaled), 2)
        self.assertTrue(all(line.endswith(b"pass=false") for line in scaled))
        self.assertIn(b"A75_STOP 1e-11 step_budget 9.892782380086391", archive.splitlines())
        rows = [json.loads(line[4:]) for line in archive.splitlines() if line.startswith(b"A75 ")]
        verdict = loop.score(data, rows)
        self.assertFalse(verdict["passed"])
        self.assertEqual(verdict["signals"], 15)
        self.assertEqual(verdict["failed"], [("kg/s", "diagonal", "J-05")])
        self.assertGreater(verdict["inventory_kg"], .001)
        results = (loop.HERE / "transfer75.md").read_text()
        expected = (f'| {verdict["maximum"]["Pa"]:.3f} | {verdict["maximum"]["kg/s"]:.5f} | '
                    f'{verdict["relative"]:.3%} | {verdict["overshoot"]:.3%} | '
                    f'{verdict["inventory_kg"]:.6f} |')
        self.assertIn(expected, results.splitlines())
        with self.assertRaises(ValueError):
            loop.score(data, rows[:-1])
        rows[1][2]["return"][0] = math.nan
        with self.assertRaises(ValueError):
            loop.score(data, rows)

    def test_exact_wave_history_is_independent_of_orientation(self):
        data = json.loads((loop.HERE / "loop75.json").read_text())
        expected = loop.reference(data, 8)
        for edge in data["network"]["edges"]:
            edge["from"], edge["to"] = edge["to"], edge["from"]
        data["network"]["edges"].reverse()
        for (p, q, m), (other_p, other_q, other_m) in zip(expected, loop.reference(data, 8), strict=True):
            self.assertAlmostEqual(m, other_m)
            for node, pressure in p.items():
                self.assertAlmostEqual(pressure, other_p[node])
            for port, flow in q.items():
                self.assertAlmostEqual(flow, -other_q[port])

    def test_exact_loop_passes_but_invalid_ports_do_not(self):
        data = json.loads((loop.HERE / "loop75.json").read_text())
        rows = []
        for i, (p, q, m) in enumerate(loop.reference(data, 8)):
            flows = {e["id"]: [q[e["id"], e[end]] for end in ("from", "to")]
                     for e in data["network"]["edges"]}
            rows.append([i/8, {n: 3e6 + x for n, x in p.items()}, flows, m])
        self.assertTrue(loop.score(data, rows)["passed"])
        for pipe, values in [("takeoff", [0., math.nan]), ("service-2", [0., .01]),
                             ("diagonal", [.01, 0.]), ("return", [0.])]:
            ports = rows[0][2]
            original = ports[pipe]
            ports[pipe] = values
            with self.subTest(pipe=pipe), self.assertRaises(ValueError):
                loop.score(data, rows)
            ports[pipe] = original
