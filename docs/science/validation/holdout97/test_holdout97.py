"""Independent controls on a one-second pipe, outside the reserved matrix."""

from copy import deepcopy
import hashlib
import math
import unittest

import score


def example(parts):
    cuts = [0, 7, 13, 22, 29, 32]
    nodes = "st" if parts == "single" else "sabcdt"
    x = dict(zip(nodes, [0, 32] if parts == "single" else cuts, strict=True))
    edges = [{"id": f"p{i}", "from": a, "to": b, "diameter_m": 1.,
              "length_m": (x[b]-x[a]) * 12.5}
             for i, (a, b) in enumerate(zip(nodes, nodes[1:]))]
    return {"id": f"test-{parts}", "cuts": cuts, "x": x, "network": {"edges": edges},
            "knots": [(0, 0), (0.25, 1), (2.25, 1), (3.25, -1), (8, 0)]}


def artificial(case, hz):
    """Impose a small, strictly decreasing bias, identical across representations."""
    rows = []
    mapping = score.projection(case)
    for i in range(8*hz + 1):
        row = score.reference(case, i/hz)
        bias = 1e-4 * 16/hz
        for k, v in row.items():
            if k == "kg":
                row[k] += bias * i/(8*hz)
            elif k not in ("p.s", "q.p0.t"):
                rest = score.REST if k.startswith("p.") else 0
                row[k] += bias * (v-rest)
        probes = score.project(mapping, row)
        mass = probes.pop("kg")
        rows.append([i/hz, probes, mass, 0., 0.])
    cells = {e["id"]: int(e["length_m"] * hz / 200) for e in case["network"]["edges"]}
    return dict(id=case["id"], hz=hz, rows=rows, cells=cells)


class Checks(unittest.TestCase):
    def test_manifest(self):
        self.assertEqual(len(score.inputs()), 9)

    def test_reflection_and_inventory(self):
        case = example("single")
        area = math.pi/4
        mass = score.REST*area/400
        withdrawal = score.reference(case, 0.25)
        self.assertEqual(withdrawal["q.p0.s"], 0)
        self.assertEqual(withdrawal["p.t"], score.REST-400/area)
        self.assertAlmostEqual(withdrawal["kg"], mass-0.125)
        # Section x1 is 7/32 s from supply. At 7/8 s, 3/32 s of the
        # outgoing ramp has passed it. The reflected wave has yet to arrive.
        mid = score.reference(case, 7/8)
        self.assertEqual(mid["q.x1"], 3/8)
        self.assertAlmostEqual(mid["p.x1"], score.REST-150/area)
        self.assertEqual(score.reference(case, 1.25)["q.p0.s"], 2)
        self.assertEqual(score.reference(case, 2.25)["p.t"], score.REST+400/area)
        # Grid-aligned breakpoints make this trapezoidal sum exact.
        previous = 0.
        for i in range(257):
            row = score.reference(case, i/32)
            t = i/32
            load = min(4*t, 1.) if t <= 2.25 else (
                1-2*(t-2.25) if t <= 3.25 else (t-8)/4.75)
            self.assertAlmostEqual(row["q.p0.t"], load)
            self.assertEqual(row["p.s"], score.REST)
            net = row["q.p0.s"]-load
            mass += (previous+net)/64
            self.assertAlmostEqual(row["kg"], mass, places=9)
            previous = net

    def test_area_weights(self):
        case = example("serial")
        case["network"]["edges"][1]["diameter_m"] = 0.5
        mapping = score.projection(case)
        self.assertEqual(mapping["p.a"], ("p.x1", 1.))
        self.assertEqual(mapping["q.p1.a"], ("q.x1", 0.25))
        self.assertEqual(mapping["q.p1.b"], ("q.x2", 0.25))

    @classmethod
    def setUpClass(cls):
        cls.cases = {c["id"]: c for c in map(example, ("single", "serial"))}
        cls.runs = [artificial(c, hz) for c in cls.cases.values() for hz in score.GRIDS]

    def test_success_and_mutations(self):
        self.assertTrue(score.score(self.cases, self.runs)["passed"])
        runs = deepcopy(self.runs)
        runs[-1]["rows"][47][1]["q.p1.a"] += 1
        runs[-1]["rows"][47][2] += 0.01
        result = score.score(self.cases, runs)
        self.assertFalse(result["passed"])
        case = result["cases"]["test-serial"]
        self.assertIn("node_kg_s", case[32]["audit"]["failed"])
        for criterion in ("analytical", "structure"):
            for key in ("q.p1.a", "kg"):
                self.assertIn(key, case[32][criterion]["failed"])
        # The altered fine-only sample must not affect the common calendar.
        self.assertFalse(case["refinement"]["failed"])
        runs[-1]["rows"][48][2] += 0.01
        case = score.score(self.cases, runs)["cases"]["test-serial"]
        self.assertEqual(case["refinement"]["failed"], ["kg"])

    def test_supply_pressure_remains_an_exact_check(self):
        run = deepcopy(self.runs[0])
        run["rows"][1][1]["p.s"] = math.nextafter(score.REST, math.inf)
        _, audit = score.checked_trace(self.cases["test-single"], run)
        self.assertEqual(audit["failed"], ["supply_pa"])
        self.assertEqual(audit["supply_mismatch_s"], [1/16])

    def test_archive_integrity(self):
        archive = score.HERE / "trace.log.gz"
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        self.assertEqual(digest, "edcd0d2656f5b0f1cba141f6a442a9caceb8e077e1b6fe0655d1d85739f2ba5e")
        self.assertEqual(len(score.records(archive)), 18)

    def test_interruption(self):
        stop = {"id": "test-single", "hz": 16, "error": "refused"}
        result = score.score(self.cases, [stop, *self.runs[1:]])
        self.assertFalse(result["passed"])
        self.assertIsNone(result["cases"]["test-single"]["refinement"])
        self.assertIsNone(result["cases"]["test-serial"][16]["structure"])

    def test_strict_input(self):
        for runs in [self.runs[:-1], self.runs + self.runs]:
            with self.assertRaises(ValueError):
                score.score(self.cases, runs)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            score.unique([("hz", 16), ("hz", 16)])
        for k, value in [(0, 0.01), (1, {}), (2, math.nan), (3, True)]:
            run = deepcopy(self.runs[0])
            run["rows"][0][k] = value
            with self.assertRaises(ValueError):
                score.checked_trace(self.cases["test-single"], run)
        with self.assertRaisesRegex(ValueError, "zero analytical"):
            score.peaks([1, 2], [1, 1])


if __name__ == "__main__":
    unittest.main()
