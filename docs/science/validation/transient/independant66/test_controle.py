"""Contrôles du lecteur et des références, sans fichier produit par le moteur."""
import math
import unittest

import controle as c
import laboratoire as lab


def reference():
    dt = 0.0625
    rows = []
    for i in range(1, 337):
        t = i * dt
        signals = [base + scale * c.wave(t - lag) for _, lag, scale, base in c.PROBES]
        rows.append([t, *signals, c.stock(t), 0, 0])
    return {"dt": dt, "rows": rows, "windows": "uniform", "stages": 672}


class Oracle(unittest.TestCase):
    def test_exact_solution(self):
        for t, integral in [(0, 0), (3, 0.25), (4, 1), (6, 3), (7, 3.5), (21, -10)]:
            self.assertAlmostEqual(c.stock(t), c.BASE + c.Q * integral, places=10)
        result = c.assess(reference())
        self.assertEqual(list(c.failures(result)), [])
        p = result["probes"]["p_b"]
        self.assertEqual(p["rise"]["outside"], 0)
        self.assertEqual(p["rise"]["bias_s"], 0)
        self.assertEqual(p["reversal"]["bias_s"], 0)
        self.assertAlmostEqual(p["reversal"]["width_s"], 1.6)
        self.assertEqual(p["reversal"]["intervals_s"][1], [(18.9375, 19, 19)])

    def test_phase_width_overshoot_and_stock(self):
        run = reference()
        for row in run["rows"]:
            t = row[0]
            row[2] = c.P0 + 2000 * c.wave(t - 12.25)
            row[3] = c.P0 + 2000 * c.wave(t - 12) * 1.1
            row[7] += 0.002
        result = c.assess(run)
        self.assertEqual(result["probes"]["p_a"]["rise"]["outside"], 3)
        failures = list(c.failures(result))
        for key in ("p_a rise phase", "p_a reversal phase", "p_b overshoot",
                    "p_b rise width", "stock"):
            self.assertIn(key, failures)

    def test_ambiguous_crossing(self):
        run = reference()
        run["rows"][115][1] = c.P0 + 400
        self.assertIn("p_j rise crossings", list(c.failures(c.assess(run))))

    def test_integrity(self):
        for column, value in [(0, 0), (4, 1), (7, float("nan")), (9, 2e-7)]:
            run = reference()
            run["rows"][25][column] = value
            with self.assertRaises(ValueError):
                c.assess(run)
        with self.assertRaises(ValueError):
            c.campaign([])

    def test_campaign(self):
        grids = []
        pairs = [(dx, dt, "uniform") for dx in c.DX for dt in c.DT]
        pairs.extend((12.5, 0.25, mode) for mode in ("commands", "arrivals", "propagation"))
        for dx, dt, mode in pairs:
            floor = dx / (800 * (1 - 1 / math.sqrt(2)))
            if dt < floor:
                grids.append(dict(dx=dx, dt=dt, floor=floor, stop=[0, 2]))
                continue
            rows = []
            for row in reference()["rows"]:
                t = row[0]
                if t % dt and not any(a < t < b for a, b in c.WINDOWS[mode]):
                    continue
                # Erreur contrôlée sur les six sondes. Même gain pour les débits.
                for i, (_, _, _, base) in enumerate(c.PROBES, 1):
                    row[i] += (row[i] - base) * dx / 1000
                rows.append(row)
            grids.append(dict(dx=dx, dt=dt, floor=floor, windows=mode, newton=1e-8,
                              rows=rows, stages=2 * len(rows)))
        report = c.campaign(grids)
        self.assertEqual(report["failures"], [])
        self.assertEqual([run["steps"] for run in report["grids"][-3:]], [204, 288, 306])
        self.assertEqual(report["versus_fine"]["propagation"]["common_times"], 306)
        self.assertEqual(report["versus_fine"]["arrivals"]["pressure_pa"], 0)
        grids[-2]["rows"][5][1] += 200
        self.assertIn("p_j max_relative_to_amplitude",
                      c.campaign(grids)["window_failures"]["arrivals"])
        with self.assertRaises(ValueError):
            c.campaign(grids + [grids[0]])

    def test_delayed_closure(self):
        runs = []
        for dt, tol in [(0.25, 0.25), (0.125, 0.125), (0.125, 0.01)]:
            runs.append({"dt": dt, "tolerance": tol,
                         "event": {"bracket_start_s": 7, "trigger_time_s": 7 + dt,
                                   "action_time_s": 8.5 + dt, "tolerance_met": tol >= dt},
                         "monitor": {"status": "sampled" if tol >= dt else "unresolved"},
                         "actual_error_kg": 0, "ideal_error_kg": c.Q * (0.0625 - dt)})
        self.assertTrue(all(r["contains_exact"] for r in c.valves(runs)))
        runs[0]["ideal_error_kg"] = 0
        with self.assertRaises(ValueError):
            c.valves(runs)

    def test_public_measurements(self):
        self.assertEqual(lab.classify(-0.2, 0.2), "accord")
        self.assertEqual(lab.classify(-0.21, -0.2), "sensible")
        result = lab.review(lab.BASE / "trace.csv")
        self.assertEqual(result["N=0.07"]["tôt"], 9)
        self.assertFalse(result["N=0.07"]["compatible"])
        self.assertEqual(result["tous"]["sensible"], 2)
