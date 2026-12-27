"""Contrôles des paires Newton sur enregistrements synthétiques."""

from copy import deepcopy
import json
from pathlib import Path
import unittest

import paires59 as pairs


def row(key):
    law, estimator, pair, arm = key
    stations = {str(i): {"command": "forced_bypass"} for i in range(29)}
    proof = dict(series_sha256="b" * 64, pipe_storage=law, estimator=estimator,
                 adaptive=True, max_seconds=300)
    detail = dict.fromkeys(pairs.FIELDS, 1)
    detail.update(accepted_steps=288, rejected_steps=0, initializer_ms=1, simulated_seconds=86400,
                  implicit_stages=1728 if estimator == "step_doubling" else 580,
                  terminal_state_hash="c" * 64, station_modes_at_end=dict.fromkeys(stations, "bypass"),
                  requested_newton_policy=arm, accepted_mode_changes=0, cells=3533,
                  physical_pipes=141, proof=proof)
    duration = (pair or 10) * (100 if arm == "reference" else 75)
    record = dict(dataset="GasLib-135", study="transient", scenario="published_flows",
                  budget_ms=2000, outcome="within_budget", duration_ms=duration,
                  nomination="nomination_1", worker_budget=2, rayon_threads=2,
                  pressure_boundaries={"source_1": 6e6}, mass_boundaries=104, station_commands=stations,
                  conditions_hash="a" * 64, network_hash="a" * 64,
                  input_hashes={f"GasLib-135.{ext}": "f" * 64 for ext in ("net", "cs", "scn")},
                  detail=detail)
    return dict(key=key, record=record, binary_sha256="a" * 64, returncode=0,
                cpu_s=duration / 1000, elapsed_s=2, peak_rss_kib=100)


class AutoComparison(unittest.TestCase):
    def setUp(self):
        self.rows = [row(key) for key in pairs.schedule(2)]

    def test_strict_order_excludes_warmup(self):
        self.assertEqual(len(self.rows), 24)
        self.assertEqual([r["key"][-1] for r in self.rows[:6]],
                         ["reference", "auto", "auto", "reference", "reference", "auto"])
        result = pairs.analyze(self.rows, 2)
        self.assertFalse(result["performance_qualified"])
        self.assertEqual(len(result["comparisons"]), 4)
        for group in result["comparisons"].values():
            self.assertEqual(group["reference"]["duration_ms"]["median"], 150)
            self.assertEqual(group["duration_ms_paired_change_percent"]["median"], -25)
        for bad in (self.rows[:-1], self.rows[::-1], self.rows + self.rows):
            with self.assertRaises(ValueError):
                pairs.analyze(bad, 2)

    def test_default_requires_unset_override_and_auto_policy(self):
        arms = pairs.DEFAULT_ARMS
        runs = [row(key) for key in pairs.schedule(1, arms)]
        for run in runs:
            detail = run["record"]["detail"]
            inherited = run["key"][-1] == "default"
            detail["proof"]["newton_default"] = inherited
            if inherited:
                detail["requested_newton_policy"] = "auto"
        report = pairs.analyze(runs, 1, arms)
        self.assertEqual(report["first_measured_order"], ("default", "reference"))
        self.assertEqual(report["policies"], {
            "default": dict(newton_default=True, requested_newton_policy="auto"),
            "reference": dict(newton_default=False, requested_newton_policy="reference"),
        })
        incomplete = deepcopy(runs)
        del incomplete[0]["record"]["detail"]["proof"]["newton_default"]
        with self.assertRaises(ValueError):
            pairs.analyze(incomplete, 1, arms)
        for group in report["comparisons"].values():
            self.assertEqual(group["default"]["duration_ms"]["values"], [75])
        for index, field, value in [(0, "marker", True), (1, "marker", False),
                                    (2, "policy", "reference"), (3, "policy", "auto")]:
            altered = deepcopy(runs)
            detail = altered[index]["record"]["detail"]
            if field == "marker":
                detail["proof"]["newton_default"] = value
            else:
                detail["requested_newton_policy"] = value
            with self.subTest(index=index), self.assertRaises(ValueError):
                pairs.analyze(altered, 1, arms)

    def test_rejects_changes_despite_unchanged_terminal_hash(self):
        for path, replacement in [
            (["binary_sha256"], "d" * 64),
            (["record", "network_hash"], "e" * 64),
            (["record", "detail", "proof", "series_sha256"], "f" * 64),
            (["record", "detail", "requested_newton_policy"], "predict"),
            (["record", "detail", "proof", "pipe_storage"], "isentropic"),
            (["record", "detail", "timing"], {}),
            (["record", "detail", "linepack_balance_error_kg"], 2),
        ]:
            rows = deepcopy(self.rows)
            target = rows[-1]
            for part in path[:-1]:
                target = target[part]
            target[path[-1]] = replacement
            with self.subTest(path=path), self.assertRaises(ValueError):
                pairs.analyze(rows, 2)


class PublishedPairs(unittest.TestCase):
    def check_report(self, filename, arms):
        data = json.loads(Path(__file__).with_name(filename).read_bytes())
        self.assertFalse(data["performance_qualified"])
        self.assertTrue(pairs.digest(data["binary_sha256"]))
        self.assertEqual((data["pairs"], data["warmup_pairs"]), (20, 1))
        self.assertEqual(data["first_measured_order"], list(reversed(arms)))
        groups = data["comparisons"]
        self.assertEqual(set(groups), {f"{s}/{e}" for s in pairs.LAWS for e in pairs.ESTIMATORS})
        for key, group in groups.items():
            proof = group["identity"]["proof"]
            self.assertEqual(key, f'{proof["pipe_storage"]}/{proof["estimator"]}')
            self.assertTrue(pairs.digest(proof["series_sha256"]))
            for field in ("duration_ms", "cpu_s"):
                base, auto = (group[name][field]["values"] for name in arms)
                self.assertEqual((len(base), len(auto)), (20, 20))
                for name, values in zip(arms, (base, auto)):
                    self.assertEqual(group[name][field], pairs.metrics(values))
                changes = [100 * (y / x - 1) for x, y in zip(base, auto)]
                self.assertEqual(group[field + "_paired_change_percent"], pairs.metrics(changes))
        return data

    def test_published_comparisons(self):
        old = self.check_report("paires59.json", pairs.ARMS)
        new = self.check_report("paires60.json", pairs.DEFAULT_ARMS)
        self.assertEqual(new["policies"], {
            "default": dict(newton_default=True, requested_newton_policy="auto"),
            "reference": dict(newton_default=False, requested_newton_policy="reference"),
        })
        self.assertEqual(new["inputs"], old["inputs"])
        self.assertEqual(new["settings"], old["settings"])
        for key, group in new["comparisons"].items():
            self.assertEqual(group["identity"], old["comparisons"][key]["identity"], key)


if __name__ == "__main__":
    unittest.main()
