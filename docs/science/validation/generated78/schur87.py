"""Independent linear TR-BDF2 box solver for the generated78 control.

Pressure excursions are nodal. At each implicit stage eliminate both
end flows of every cell, solve only for pressures, then recover flows.
See schur87.md for the signed equations and conditioning bound.
"""

import argparse
import json
from math import fsum, isfinite, pi, sqrt
from pathlib import Path

import score

GAMMA = 2 - sqrt(2)
ALPHA = -(1 - GAMMA)**2 / (GAMMA * (2 - GAMMA))


class Boxes:
    """Uniform spacing, one fixed source at rest and signed mass loads."""

    def __init__(self, case, dx=25., dt=0.125, speed=400.):
        self.dt, self.dx, self.speed = dt, dx, speed
        self.theta = dx / (speed * GAMMA * dt)
        if not 0 < self.theta < 1:
            raise ValueError("outside strict inverse Courant domain")
        self.rho = (1 - self.theta**2) / (1 + self.theta**2)
        self.knots = case["conditions"]
        initial = self.knots[0]
        self.source, = initial["pressure_pa_abs"]
        self.rest = initial["pressure_pa_abs"][self.source]
        if (self.knots[0]["time_s"] != 0 or any(initial["mass_injection_kg_s"].values())
                or any(k["pressure_pa_abs"] != initial["pressure_pa_abs"]
                       or k["mass_injection_kg_s"].keys() != initial["mass_injection_kg_s"].keys()
                       or k["time_s"] % dt for k in self.knots)
                or any(a["time_s"] >= b["time_s"] for a, b in zip(self.knots, self.knots[1:]))):
            raise ValueError("require rest and an aligned linear calendar")
        self.nodes = {n["id"]: i for i, n in enumerate(case["network"]["nodes"])}
        self.cells, self.ports = [], {}
        size = len(self.nodes)
        for edge in case["network"]["edges"]:
            steps = edge["length_m"] / dx
            area = pi * edge["diameter_m"]**2 / 4
            if steps < 1 or not steps.is_integer() or not 0 < area < float("inf"):
                raise ValueError("invalid uniform grid")
            first = len(self.cells)
            i = self.nodes[edge["from"]]
            for k in range(int(steps)):
                if k + 1 == steps:
                    j = self.nodes[edge["to"]]
                else:
                    j, size = size, size + 1
                self.cells.append((i, j, area / speed))
                i = j
            self.ports[edge["id"]] = first, len(self.cells) - 1
        self.diag = [0.] * size
        self.neighbors = [[] for _ in range(size)]
        for i, j, z in self.cells:
            diag = z * (self.theta + 1 / self.theta) / 2
            for u, v in ((i, j), (j, i)):
                self.diag[u] += diag
                self.neighbors[u].append((v, diag * self.rho))
        self.peak = dict(pressure_pa=0., row_kg_s=0., node_kg_s=0., iterations=0)

    def loads(self, t):
        rhs = [0.] * len(self.diag)
        for left, right in zip(self.knots, self.knots[1:]):
            if t <= right["time_s"]:
                w = (t - left["time_s"]) / (right["time_s"] - left["time_s"])
                for node, a in left["mass_injection_kg_s"].items():
                    b = right["mass_injection_kg_s"][node]
                    rhs[self.nodes[node]] = a + w * (b - a)
                return rhs
        raise ValueError("outside calendar")

    def pressures(self, rhs):
        x = [0.] * len(rhs)
        source = self.nodes[self.source]
        for k in range(1, 65):
            y = [(b + fsum(w * x[j] for j, w in row)) / d
                 for b, row, d in zip(rhs, self.neighbors, self.diag, strict=True)]
            y[source] = 0.
            defect = max(abs(a - b) for a, b in zip(x, y))
            if defect <= 1e-9 and all(isfinite(a) and self.rest + a > 0 for a in x):
                self.peak["iterations"] = max(k, self.peak["iterations"])
                self.peak["pressure_pa"] = max(defect, self.peak["pressure_pa"])
                return x  # y-x is the scaled residual at x
            x = y
        raise ArithmeticError("Jacobi iteration limit")

    def stage(self, t, history, trapezoid):
        p, old = history
        load = self.loads(t)
        rhs = load.copy()
        constants = []
        for (i, j, z), (q, r) in zip(self.cells, old, strict=True):
            a = q + r
            b = -z * self.theta * (p[i] + p[j])
            if trapezoid:
                a += z / self.theta * (p[i] - p[j])
                b -= q - r
            constants.append((a, b))
            rhs[i] -= (a + b) / 2
            rhs[j] -= (b - a) / 2
        x = self.pressures(rhs)
        flows = []
        for (i, j, z), (a, b), (qp, rp) in zip(self.cells, constants, old, strict=True):
            total = a + z / self.theta * (x[i] - x[j])
            delta = b + z * self.theta * (x[i] + x[j])
            q, r = (total + delta) / 2, (total - delta) / 2
            flows.append((q, r))
            load[i] -= q
            load[j] += r
            i0, j0 = p[i], p[j]
            mass = q - r + (qp - rp if trapezoid else 0.) - z * self.theta * ((x[i] - i0) + (x[j] - j0))
            drive = x[i] - x[j] + (i0 - j0 if trapezoid else 0.)
            momentum = q - qp + (r - rp) - z / self.theta * drive
            if not all(map(isfinite, (mass, momentum, q, r))):
                raise ArithmeticError("nonfinite cell")
            self.peak["row_kg_s"] = max(self.peak["row_kg_s"], abs(mass), abs(momentum))
        load[self.nodes[self.source]] = 0.
        self.peak["node_kg_s"] = max(self.peak["node_kg_s"], max(map(abs, load)))
        if max(self.peak["node_kg_s"], self.peak["row_kg_s"]) > 1e-10:
            raise ArithmeticError("stage balance")
        return x, flows

    def trace(self):
        def mix(a, b):
            return b + ALPHA * (a - b)

        x, f = [0.] * len(self.diag), [(0., 0.)] * len(self.cells)
        for k in range(1 + int(self.knots[-1]["time_s"] / self.dt)):
            if k:
                y, g = self.stage((k - 1 + GAMMA) * self.dt, (x, f), True)
                history = ([mix(a, b) for a, b in zip(x, y)],
                           [(mix(q, u), mix(r, v)) for (q, r), (u, v) in zip(f, g)])
                x, f = self.stage(k * self.dt, history, False)
            mass = self.dx / self.speed * fsum(
                z * (self.rest + (x[i] + x[j]) / 2) for i, j, z in self.cells)
            yield [k * self.dt, {n: self.rest + x[i] for n, i in self.nodes.items()},
                   {e: [f[i][0], f[j][1]] for e, (i, j) in self.ports.items()}, mass]


def gaps(reference, rows):
    maxima = {k: 0. for k in score.GAPS}

    def observe(key, a, b):
        if not isfinite(b):
            raise ValueError("nonfinite solver value")
        maxima[key] = max(maxima[key], abs(a - b))

    for (t, p, q, m), (s, r, f, u) in zip(reference, rows, strict=True):
        if t != s or p.keys() != r.keys() or q.keys() != f.keys():
            raise ValueError("calendar or probe mismatch")
        observe("inventory_kg", m, u)
        for node in p:
            observe("pressure_pa", p[node], r[node])
        for edge in q:
            for a, b in zip(q[edge], f[edge], strict=True):
                observe("flow_kg_s", a, b)
    return dict(maxima=maxima, failed=score.assess(maxima, score.GAPS))


def compare(paths):
    cases = score.inputs()
    controls = {}
    for policy, path in zip(("Auto", "Refine"), paths, strict=True):
        rows = [r for r in score.records(path) if r["change"] == "baseline"]
        if (len(rows) != len(cases) or {r["id"] for r in rows} != cases.keys()
                or any(r["newton_policy"] != policy or r["relative_tolerance"] != 1e-8 for r in rows)):
            raise ValueError("invalid controls")
        controls[policy] = {r["id"]: r for r in rows}
    for name, case in cases.items():
        solver = Boxes(case)
        reference = list(solver.trace())
        result = score.loop.score(score.explicit_leaves(case), reference)
        report = dict(peak=solver.peak, signals=result["signals"], failed=result["failed"],
                      inventory_kg=result["inventory_kg"])
        for policy, logs in controls.items():
            row = logs[name]
            report[policy] = ({"error": row["error"]} if "error" in row
                              else gaps(reference, row["rows"]))
        yield name, report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs=2, type=Path)
    args = parser.parse_args()
    print(json.dumps(dict(compare(args.logs)), indent=2, allow_nan=False, sort_keys=True))
