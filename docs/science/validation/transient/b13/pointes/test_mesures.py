"""Relecture des mesures compactes sans exécution du solveur."""

import json
from pathlib import Path
from statistics import median
import unittest

HERE = Path(__file__).parent
DATA = json.loads((HERE / "mesures.json").read_text(encoding="utf-8"))
TEXT = (HERE / "README.md").read_text(encoding="utf-8")
LIMITS = {"pressure_pa_abs": 100, "mass_flow_kg_s": .01, "linepack_kg": 10}
METHODS = {"default": "Doublement", "embedded": "Embarqué"}
PEAKS = {"1.0001": "0,01 %", "1.01": "1 %", "1.10": "10 %"}


def fmt(x, digits=3):
    return f"{x:.{digits}f}".replace(".", ",")


def triple(values, field):
    return " | ".join(fmt(values[k][field], decimals)
                      for k, decimals in zip(LIMITS, (4, 8, 4), strict=True))


class PublishedResults(unittest.TestCase):
    def test_reference_and_sampling(self):
        self.assertEqual(DATA["ramps"].keys(), PEAKS.keys())
        for factor, ramp in DATA["ramps"].items():
            for n, seconds in (("fine", 75), ("coarse", 150)):
                row = ramp["fixed"][n]
                self.assertEqual((row["min_step_s"], row["max_step_s"]), (seconds, seconds))
                self.assertEqual((row["accepted"] * seconds, row["rejected"]), (86400, 0))
                self.assertLessEqual(abs(row["balance_kg"]), .001)
            for k, limit in LIMITS.items():
                self.assertTrue(0 <= ramp["reference"][k]["absolute"] <= limit / 4)
                peak = ramp["hourly_sampling"][k]
                self.assertTrue(3600 <= peak["start_s"] < peak["time_s"] < peak["end_s"] <= 86400)
                self.assertEqual(peak["end_s"] - peak["start_s"], 3600)
                self.assertEqual(peak["time_s"] % 75, 0)
                self.assertEqual(max(min(peak["left"], peak["right"]) - peak["value"],
                                     peak["value"] - max(peak["left"], peak["right"]), 0),
                                 peak["excess"])
            self.assertIn(f'| {PEAKS[factor]} | {triple(ramp["reference"], "absolute")} | oui |', TEXT)
            self.assertIn(f'| {PEAKS[factor]} | {triple(ramp["hourly_sampling"], "excess")} |', TEXT)
        window = DATA["inventory_window"]
        peak = DATA["ramps"][window["factor"]]["hourly_sampling"]["linepack_kg"]
        series = window["linepack_kg"]
        self.assertEqual((series[0], min(series), series[-1]), (peak["left"], peak["value"], peak["right"]))
        self.assertEqual(window["start_s"] + window["step_s"] * series.index(min(series)), peak["time_s"])

    def test_accuracy_and_failures(self):
        for factor, ramp in DATA["ramps"].items():
            for ceiling in ("300", "3600"):
                for key, name in METHODS.items():
                    row = ramp["adaptive"][ceiling][key]
                    prefix = f"| {PEAKS[factor]} | {ceiling} | {name} | "
                    if factor == "1.10":
                        self.assertIn("43200.000000000 s", row["failure"])
                        self.assertIn(prefix + "- | - | - | - | - | incomplet |", TEXT)
                        continue
                    self.assertLessEqual(abs(row["balance_kg"]), .001)
                    self.assertTrue(row["passed"])
                    for k, limit in LIMITS.items():
                        self.assertTrue(0 <= row["maxima"][k]["absolute"] <= limit)
                    self.assertIn(prefix + f'{row["accepted"]} / {row["rejected"]} | '
                                  f'{triple(row["maxima"], "absolute")} | '
                                  f'{fmt(abs(row["balance_kg"]) * 1000, 4)} | oui |', TEXT)
        for ceiling in ("300", "3600"):
            diag = DATA["diagnostic"][ceiling]
            self.assertIn("43200.000000000 s", diag["embedded"]["failure"])
            row = diag["default"]
            gap = row["maxima"]["linepack_kg"]["absolute"]
            self.assertEqual(row["passed"], ceiling == "300")
            self.assertEqual(gap <= LIMITS["linepack_kg"], row["passed"])
            self.assertLessEqual(abs(row["balance_kg"]), .001)
            self.assertIn(f'| {fmt(row["simulation_ms"] / 1000)} | {row["accepted"]} / '
                          f'{row["rejected"]} | {fmt(gap)} |', TEXT)

    def test_times(self):
        for factor in ("1.0001", "1.01"):
            for key, name in METHODS.items():
                row = DATA["ramps"][factor]["adaptive"]["3600"][key]
                times = [ms / 1000 for ms in row["measured_ms"]]
                elapsed = row["process_s"]
                self.assertEqual(len(times), 5)
                self.assertTrue(all(0 < a <= b for a, b in zip(times, elapsed, strict=True)))
                self.assertIn(f"| {PEAKS[factor]} | {name} | {fmt(median(times))} | "
                              f"{fmt(min(times))} à {fmt(max(times))} | {sum(t < 2 for t in times)}/5 | "
                              f"{fmt(median(elapsed))} |", TEXT)
