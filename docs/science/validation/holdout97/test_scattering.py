"""Second reference for the nine matched paths, using local characteristic waves."""

from collections import defaultdict, deque
from decimal import Decimal as D, localcontext
import unittest

import score

PI = D("3.141592653589793238462643383279502884197")
HZ = 32


def ticks(seconds):
    n = D(str(seconds)) * HZ
    if n != int(n) or n < 0:
        raise ValueError("unresolved delay or knot")
    return int(n)


def propagate(case):
    """Use only the graph and withdrawal knots, never a matched-area assumption."""
    edges = case["network"]["edges"]
    ports = defaultdict(list)
    arrivals = {}
    mass = D(0)
    for edge in edges:
        a, b = edge["from"], edge["to"]
        length = D(str(edge["length_m"]))
        area = PI * D(str(edge["diameter_m"]))**2 / 4
        mass += area * length * 3_000_000 / 400**2
        n = ticks(length / 400)
        if len(edges) == 1:
            cuts = case["cuts"]
            if cuts[0] != 0 or cuts[-1] != n:
                raise ValueError("inconsistent locations")
            nodes = [(offset, f"x{i}") for i, offset in enumerate(cuts[1:-1], 1)]
        else:
            nodes = []
        path = [(0, a), *nodes, (n, b)]
        for (start, u), (end, v) in zip(path, path[1:]):
            if end <= start:
                raise ValueError("empty segment")
            for here, other, sign in ((u, v, 1), (v, u, -1)):
                port = (edge["id"], here, other)
                ports[here].append((port, area / 400, sign))
                arrivals[port] = deque([D(0)] * (end-start))
    knots = [(ticks(t), D(str(q))) for t, q in case["knots"]]
    if knots[0] != (0, 0) or any(t >= s for (t, _), (s, _) in zip(knots, knots[1:])):
        raise ValueError("expected ordered loads from rest")
    previous = D(0)
    solution = []
    for k in range(knots[-1][0]+1):
        (i, a), (j, b) = next((l, r) for l, r in zip(knots, knots[1:]) if l[0] <= k <= r[0])
        withdrawal = a + (b-a)*(k-i)/(j-i)
        incoming = {p: queue.popleft() for p, queue in arrivals.items()}
        row = {}
        rate = -withdrawal
        for node, ends in ports.items():
            prescribed = -withdrawal if node == "t" else D(0)
            x = D(0) if node == "s" else (
                prescribed + 2*sum(y*incoming[p] for p, y, _ in ends)
            ) / sum(y for _, y, _ in ends)
            row["p."+node] = 3_000_000 + x
            for port, y, sign in ends:
                edge, here, other = port
                arrivals[edge, other, here].append(x-incoming[port])
                flow = y*(x-2*incoming[port])
                if here == "s":
                    rate += flow
                if here in case["x"]:
                    row[f"q.{edge}.{here}"] = sign*flow
                elif sign == 1:
                    row["q."+here] = flow
        if k:
            mass += (previous+rate)/(2*HZ)
        previous = rate
        row["kg"] = mass
        solution.append({key: float(v) for key, v in row.items()})
    return solution


class WaveReview(unittest.TestCase):
    def test_calendar(self):
        for t in (0.01, -1):
            with self.assertRaises(ValueError):
                ticks(t)

    def test_local_waves_against_reduction_and_archive(self):
        limits = {"p": 1e-7, "q": 1e-11, "kg": 1e-8}
        gaps = dict.fromkeys(limits, 0.)
        misses = {16: [0, 0], 32: [0, 0]}
        cases = score.inputs()
        records = score.records(score.HERE / "trace.log.gz")
        self.assertCountEqual([(r["id"], r["hz"]) for r in records],
                              [(c, hz) for c in cases for hz in misses])
        for name, case in cases.items():
            with localcontext() as ctx:
                ctx.prec = 40
                truth = propagate(case)
            mapping = score.projection(case)
            for i, row in enumerate(truth):
                reduced = score.project(mapping, score.reference(case, i/HZ))
                self.assertEqual(row.keys(), reduced.keys())
                for key, value in row.items():
                    unit = key.split(".")[0]
                    gaps[unit] = max(gaps[unit], abs(value-reduced[key]))
            for run in (r for r in records if r["id"] == name):
                hz = run["hz"]
                exact = truth[::HZ//hz]
                self.assertEqual(len(run["rows"]), len(exact))
                measured = []
                for i, (t, probes, mass, _, _) in enumerate(run["rows"]):
                    self.assertEqual(t, i/hz)
                    measured.append(dict(probes, kg=mass))
                for key in exact[0]:
                    if key == "p.s" or (key.startswith("q.") and key.endswith(".t")):
                        continue
                    error = max(abs(m[key]-e[key]) for m, e in zip(measured, exact, strict=True))
                    # An excursion outside the exact range cannot exceed the max point error.
                    if key == "kg":
                        misses[hz][1] += error > 0.001
                    else:
                        amplitude = max(abs(row[key]-exact[0][key]) for row in exact)
                        self.assertGreater(amplitude, 0)
                        misses[hz][0] += error > 0.05*amplitude
        for unit, gap in gaps.items():
            self.assertLessEqual(gap, limits[unit], unit)
        self.assertEqual(misses, {16: [128, 9], 32: [77, 9]})
        if __name__ == "__main__":
            print("reference gaps", gaps, "archived misses", misses)


if __name__ == "__main__":
    unittest.main()
