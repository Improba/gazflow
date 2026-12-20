"""Relecture des maxima et des décisions du raffinement, sans données GasLib."""
import json
from math import isfinite, log2
from pathlib import Path
import unittest

from raffinement import M, P, Q, compare, grid

HERE = Path(__file__).parent
DATA = json.loads((HERE / "raffinement.json").read_bytes())
REPORT = (HERE / "raffinement.md").read_text(encoding="utf-8")
LIMITS = {P: 100, Q: .01, M: 10}


def fmt(x, digits=3):
    return f"{x:.{digits}f}".replace(".", ",").replace("-", "−")


def triple(record):
    return " | ".join(fmt(record["maxima"][k]["absolute"], n)
                      for k, n in zip(LIMITS, (6, 9, 6), strict=True))


class Grid(unittest.TestCase):
    def test_control_points(self):
        rows = [dict(time_s=t, pressure_pa_abs=dict.fromkeys(range(135), 1.0),
                     mass_flow_kg_s=dict.fromkeys(range(170), -1.0), linepack_kg=10.)
                for t in range(3600, 86401, 3600)]
        other = [dict(r) for r in rows]
        other[-1][Q] = dict.fromkeys(range(170), 1.0)
        other[0][M] = 9.
        report = compare(rows, other)
        self.assertEqual(report["maxima"][Q]["absolute"], 2.)
        self.assertEqual(report["change_gap_kg"], -1.)
        with self.assertRaises(ValueError):
            grid(rows[:-1], 3600)
        with self.assertRaises(ValueError):
            grid(rows, 3600, 75)
        with self.assertRaises(ValueError):
            grid([*rows[:2], *rows[1:]], 3600)
        with self.assertRaises(ValueError):
            compare(rows, [dict(r, mass_flow_kg_s=dict.fromkeys(range(1, 171), 1.0)) for r in rows])
        with self.assertRaises(ValueError):
            grid([dict(rows[0], linepack_kg=float("nan")), *rows[1:]], 3600)

    def test_sources_and_steps(self):
        old = json.loads((HERE / "mesures.json").read_bytes())
        fixed = old["ramps"]["1.10"]["fixed"]
        records = DATA["runs"]
        self.assertEqual(set(records), {"150", "75", "37.5", "18.75", "300", "900", "1800", "3600",
                                        "1000m75", "500m75", "1000m37.5"})
        for name, run in records.items():
            for field in ("trajectory_sha256", "terminal_sha256", "full_samples_sha256", "binary_sha256"):
                self.assertRegex(run[field], r"^[0-9a-f]{64}$")
            self.assertLessEqual(abs(run["balance_kg"]), .001)
            self.assertGreater(run["simulation_ms"], 2000)
            if name in ("300", "900", "1800", "3600"):
                self.assertGreaterEqual(run["stages"], 6 * run["accepted"] + 2 * run["rejected"])
            else:
                self.assertEqual(run["accepted"] * float(name.split("m")[-1]), 86400)
                self.assertEqual(run["rejected"], 0)
                self.assertEqual(run["stages"], 2 * run["accepted"])
        for key, original in [("150", fixed["coarse"]), ("75", fixed["fine"]),
                              *((i, old["diagnostic"][i]["default"]) for i in ("300", "3600"))]:
            for field in ("trajectory_sha256", "terminal_sha256", "full_samples_sha256", "simulation_ms"):
                self.assertEqual(records[key][field], original[field])
        self.assertEqual(records["1000m75"]["cells"], records["1000m37.5"]["cells"])
        self.assertLess(records["75"]["cells"], records["1000m75"]["cells"])
        self.assertLess(records["1000m75"]["cells"], records["500m75"]["cells"])

    def test_initial_inventory(self):
        initial = DATA["initial"]
        for key, series in (("2000", "75"), ("1000", "1000m75"), ("500", "500m75")):
            self.assertEqual(initial[key]["cells"], DATA["runs"][series]["cells"])
            self.assertRegex(initial[key]["initial_state_sha256"], r"^[0-9a-f]{64}$")
        for a, b, pair in (("2000", "1000", "75/1000m75"), ("1000", "500", "1000m75/500m75"),
                           ("2000", "500", "75/500m75")):
            start = initial[a]["linepack_kg"] - initial[b]["linepack_kg"]
            end = DATA["3600"][pair]["last_kg"]
            self.assertIn(f"| {a}/{b} | {fmt(start, 6)} | {fmt(end, 6)} | {fmt(end - start, 6)} |", REPORT)

    def test_comparisons_and_orders(self):
        for interval in ("3600", "150"):
            rows = DATA[interval]
            for row in rows.values():
                for field in LIMITS:
                    peak = row["maxima"][field]
                    self.assertTrue(0 < peak["time_s"] <= 86400 and peak["time_s"] % int(interval) == 0)
                    self.assertTrue(isfinite(peak["absolute"]))
                    self.assertEqual(abs(peak["left"] - peak["right"]), peak["absolute"])
                self.assertEqual(row["last_kg"] - row["first_kg"], row["change_gap_kg"])
            for pair in ("150/75", "75/37.5", "37.5/18.75", "150/37.5"):
                for k, limit in LIMITS.items():
                    self.assertLessEqual(rows[pair]["maxima"][k]["absolute"], limit / 4)
                    self.assertGreaterEqual(DATA["150"][pair]["maxima"][k]["absolute"],
                                            DATA["3600"][pair]["maxima"][k]["absolute"])
                self.assertIn(f'| {86400 // int(interval)} | {pair.replace(".", ",")} | {triple(rows[pair])} |', REPORT)
            for a, b in (("150/75", "75/37.5"), ("75/37.5", "37.5/18.75")):
                order = " | ".join(fmt(log2(rows[a]["maxima"][k]["absolute"] /
                                            rows[b]["maxima"][k]["absolute"]), 2) for k in LIMITS)
                self.assertIn(f'| {86400 // int(interval)} | {a.replace(".", ",")} | {order} |', REPORT)

    def test_adaptive_and_spatial(self):
        rows = DATA["3600"]
        for key in ("300", "900", "1800", "3600"):
            run = DATA["runs"][key]
            for ref in ("75", "37.5"):
                maxima = rows[key + "/" + ref]["maxima"]
                failures = [k for k, limit in LIMITS.items() if maxima[k]["absolute"] > limit]
                self.assertEqual(failures, [M] if key == "3600" else [])
            self.assertIn(f'| {key} | {run["accepted"]} / {run["rejected"]} | '
                          f'{fmt(run["simulation_ms"]/1000)} | {triple(rows[key + "/37.5"])} |', REPORT)
        for key in ("75/1000m75", "1000m75/500m75", "75/500m75", "37.5/1000m37.5"):
            row = rows[key]
            changes = " | ".join(fmt(row[k]) for k in ("first_kg", "last_kg", "change_gap_kg"))
            self.assertIn(f'| {triple(row)} | {changes} |', REPORT)
        self.assertIn(triple(rows["1000m75/1000m37.5"]), REPORT)
