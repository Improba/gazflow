"""Contrôles des relevés archivés, sans mesure de performance sur la machine de test."""

from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
from statistics import median
import unittest

HERE = Path(__file__).resolve().parent
SCIENCE = HERE.parents[2]
ROOT = SCIENCE.parents[1]
DATA = json.loads((HERE / "mesures-20-decembre.json").read_text(encoding="utf-8"))
REPORT = (HERE / "bilan-20-decembre.md").read_text(encoding="utf-8")
FACTOR = "sparse_saddle/factorize/100000"
SIMPLEX = "gerg_simplex_table/compressibility_with_derivatives"


def fmt(value, digits=3):
    return f"{value:.{digits}f}".replace(".", ",")


def variation(value, digits=1):
    return f"{value:+.{digits}f} %".replace(".", ",").replace("-", "−")


def positive(x):
    return type(x) in (float, int) and isfinite(x) and x > 0


class MeasuredPerformance(unittest.TestCase):
    def test_simulation(self):
        gas = DATA["gaslib135"]
        reference = json.loads((HERE / "residus-compacts-mesures.json").read_bytes())
        self.assertEqual(gas["revision"], DATA["triangle"]["revision"])
        self.assertEqual(gas["reference_journal_sha256"], reference["journal_sha256"])
        for key in ("conditions_sha256", "network_sha256"):
            self.assertEqual(gas[key], reference[key])
        self.assertEqual(gas["samples"]["samples_sha256"], reference["samples_sha256"])
        self.assertEqual(gas["detail"]["terminal_state_hash"], reference["terminal_state_sha256"])
        self.assertEqual(gas["columns"], ["simulate_s", "peak_rss_kib"])
        self.assertFalse(gas["phase_timers"])
        self.assertTrue(gas["same_trajectory"])
        self.assertEqual((gas["max_step_s"], gas["stations_in_bypass"], gas["rayon_threads"]),
                         (300, 29, 2))
        self.assertEqual([gas["detail"][k] for k in ("cells", "accepted_steps", "rejected_steps",
                                                      "implicit_stages", "simulated_seconds")],
                         [3533, 288, 0, 1728, 86400])
        self.assertEqual((gas["warmup"], gas["measured"], len(gas["measurements"])), (1, 5, 5))
        times, peaks = zip(*gas["measurements"], strict=True)
        for values, key in ((times, "simulation_s"), (peaks, "peak_rss_kib")):
            self.assertTrue(all(map(positive, values)))
            self.assertEqual(gas[key], dict(median=median(values), min=min(values), max=max(values)))
        self.assertEqual(gas["under_2_s"], sum(t < 2 for t in times))
        self.assertEqual(gas["under_2_s"], 0)
        self.assertIn(f"{median(peaks):,} Kio".replace(",", " "), REPORT)
        self.check_display("GasLib-135 | Simulation seule | 2", times, "s")

    def check_display(self, label, values, unit):
        numbers = " | ".join(f"{fmt(x)} {unit}" for x in (median(values), min(values), max(values)))
        self.assertIn(f"| {label} | {len(values)} | {numbers} |", REPORT)
        for path in (ROOT / "README.md", SCIENCE / "README.md"):
            self.assertIn(f"{fmt(median(values))} {unit}", path.read_text(encoding="utf-8"))

    def test_remaining_cost(self):
        proof = json.loads((HERE / "residus-compacts-mesures.json").read_bytes())
        records = [dict(zip(proof["rows_columns"], values, strict=True)) for values in proof["rows"]]
        costs = [r["simulate_ms"] / 1000 - r["newton_total_ns"] / 1e9 for r in records
                 if r["pair"] > 0 and r["arm"] == "candidate"]
        self.assertEqual(len(costs), 20)
        self.assertGreater(min(costs), 2)
        self.assertIn(f"{fmt(median(costs))} s en médiane", REPORT)

    def test_process(self):
        tri = DATA["triangle"]
        data = SCIENCE / "validation/transient/osiadacz_triangle/reference-input.json"
        self.assertEqual(tri["input"], sha256(data.read_bytes()).hexdigest())
        self.assertEqual((tri["friction"], tri["segments_per_pipe"], tri["dt_s"],
                          tri["accepted_steps"], tri["rejected_steps"], tri["rayon_threads"]),
                         ("colebrook", 1, 180, 480, 0, 1))
        times = sorted(tri["repeats_ms"])
        self.assertEqual(len(times), 20)
        self.assertTrue(all(map(positive, [tri["first_ms"], *times])))
        self.assertEqual((tri["min_ms"], tri["median_ms"], tri["p95_ms"], tri["max_ms"]),
                         (times[0], median(times), times[18], times[19]))
        self.assertIn(f"{fmt(times[18])} ms", REPORT)
        self.check_display("Triangle | Processus complet | 1", times, "ms")

    def test_criterion(self):
        ci = DATA["criterion"]
        self.assertEqual(ci["base_revision"], DATA["gaslib135"]["revision"])
        self.assertEqual(ci["columns"], ["base_ns", "candidate_ns", "change_pct"])
        self.assertEqual(ci["refusal_above_pct"], 20)
        rows = ci["comparisons"]
        self.assertEqual(len(rows), 54)
        self.assertEqual(sum(name.startswith("GasLib-") for name in rows), 12)
        failed = [set(), set()]
        for name, attempts in rows.items():
            self.assertEqual(len(attempts), 2)
            for i, (base, candidate, pct) in enumerate(attempts):
                self.assertTrue(positive(base) and positive(candidate) and isfinite(pct))
                # Les journaux arrondissent les durées à la ns, le pourcentage au dixième.
                lo = 100 * ((candidate - .5) / (base + .5) - 1)
                hi = 100 * ((candidate + .5) / (base - .5) - 1)
                self.assertTrue(lo <= pct + .05 and hi >= pct - .05, name)
                self.assertGreater(abs(pct - 20), .05, name)
                if pct > 20:
                    failed[i].add(name)
                if name in (FACTOR, SIMPLEX):
                    display = (f"{fmt(base / 1e6)} à {fmt(candidate / 1e6)} ms" if name == FACTOR
                               else f"{base} à {candidate} ns")
                    self.assertIn(f"{display} ({variation(pct)})", REPORT)
        self.assertEqual(failed, [{FACTOR}, {SIMPLEX}])
        for job in ci["jobs"]:
            self.assertIn(f'/actions/runs/{ci["run_id"]}/job/{job}', REPORT)

    def test_repeated_binary(self):
        pairs = DATA["criterion"]["local_pairs"]
        self.assertEqual(set(pairs), {FACTOR, SIMPLEX})
        for case in pairs.values():
            self.assertRegex(case["binary_sha256"], r"^[a-f0-9]{64}$")
            self.assertTrue(positive(case["warmup_ns"]))
            self.assertEqual(len(case["pairs_ns"]), 5)
            changes = []
            for first, second in case["pairs_ns"]:
                self.assertTrue(positive(first) and positive(second))
                changes.append(100 * (second / first - 1))
            self.assertLess(max(changes), 20)
            self.assertIn(f"{variation(min(changes), 2)} à {variation(max(changes), 2)}", REPORT)


if __name__ == "__main__":
    unittest.main()
