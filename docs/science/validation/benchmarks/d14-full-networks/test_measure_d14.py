"""Small synthetic B13 logs. No benchmark or GasLib files needed."""
from copy import deepcopy
from contextlib import redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import measure_d14 as d14


def resources(count, quota=None):
    return {"cpu": "test", "cores": [[i, 0, i] for i in range(count)],
            "quotas": [] if quota is None else [quota]}


def fixture(pairs=1, allocated=2, candidate=None, dedicated=False):
    campaign = {"host": resources(22), "container": resources(allocated, allocated),
                "settings": d14.SETTINGS, "started_ns": 10,
                "pairs": pairs, "dedicated": dedicated, "fixed_threads": candidate,
                "builds": {"base": "b" * 64}, "rustc": "test"}
    if candidate:
        campaign["builds"]["candidate"] = "c" * 64
    rows = []
    for trial in d14.schedule(campaign):
        record = {"dataset": "GasLib-135", "study": "transient", "scenario": "published_flows",
                  "rayon_threads": trial["threads"], "worker_budget": allocated,
                  "budget_ms": 2000, "duration_ms": 4000 / trial["threads"] if trial["pair"] else 9999,
                  "network_hash": "e" * 64, "conditions_hash": "f" * 64,
                  "input_hashes": {f"GasLib-135.{ext}": "d" * 64 for ext in ("net", "cs", "scn")},
                  "station_commands": {str(i): {"command": "forced_bypass"} for i in range(29)},
                  "pressure_boundaries": {"source_1": 6000000.0},
                  "detail": {"simulated_seconds": 86400, "accepted_steps": 288, "rejected_steps": 0,
                             "cells": 3533, "physical_pipes": 141, "implicit_stages": 1728,
                             "factorizations": 2, "accepted_mode_changes": 0,
                             "station_modes_at_end": {str(i): "bypass" for i in range(29)},
                             "max_local_balance_error_kg_s": 1e-12, "max_local_relative_imbalance": 1e-12,
                             "linepack_balance_error_kg": 1e-5, "initializer_ms": 20,
                             "terminal_state_hash": "c" * 64,
                             "timing": {"calls_ns": {key: [2, 20] for key in d14.PHASES},
                                        "serialization_ms": 20, "sample_bytes": 100,
                                        "samples_sha256": "a" * 64}}}
        record["outcome"] = "within_budget" if record["duration_ms"] < 2000 else "over_budget"
        rows.append(dict(trial, campaign=deepcopy(campaign), record=record, peak_rss_kib=100,
                         cpu_s=3.0, elapsed_s=11.0))
    return rows


class TestBudget(unittest.TestCase):
    def test_shared_cli_records_only_the_budget_and_rechecks_snapshot(self):
        output = StringIO()
        with patch("sys.argv", ["measure_d14", "host", "--shared"]), redirect_stdout(output), \
                patch.object(d14, "resources", return_value=resources(22)):
            d14.main()
        host = json.loads(output.getvalue())
        self.assertEqual(host, dict(resources(22), mode="shared"))
        with TemporaryDirectory() as directory:
            path = Path(directory)
            (path / "host").write_text(output.getvalue())
            (path / "binary").write_bytes(b"synthetic")
            args = ["measure_d14", "run", str(path / "binary"), str(path / "log"),
                    "--host", str(path / "host")]
            env = d14.budget.allocate(range(22), [], 2, 1, 2)["environment"]
            prepared = iter(fixture())

            def simulated(binary, trial, campaign):
                return dict(next(prepared), **trial, campaign=campaign)

            output = StringIO()
            with patch("sys.argv", args), redirect_stdout(output), \
                    patch.dict(os.environ, dict(env, OTHER="private"), clear=True), \
                    patch.object(d14, "resources", return_value=resources(22, 2)), \
                    patch.object(d14.subprocess, "check_output", return_value="rustc test"), \
                    patch.object(d14, "run", side_effect=simulated):
                d14.main()
                args.append("--dedicated")
                with self.assertRaises(ValueError):
                    d14.main()
            result = json.loads(output.getvalue())
            self.assertEqual(result["campaign"]["shared_environment"], env)
            self.assertEqual(result, d14.reduce_samples([json.loads(r) for r in
                                                         (path / "log").read_text().splitlines()]))

    def test_capacity_including_ancestor_and_fractional_limit(self):
        for count, expected in ((1, .5), (2, 1), (4, 2), (22, 4)):
            self.assertEqual(d14.allowance(resources(count)), expected)
        host = resources(22)
        host["quotas"] = [12, 1.5, 5]
        self.assertEqual(d14.allowance(host), .75)
        self.assertEqual(d14.workers(host, resources(1, .75)), 1)
        for unsafe in (resources(1, .8), resources(1), resources(2, 2)):
            with self.assertRaises(ValueError):
                d14.workers(host, unsafe)

    def test_constrained_container(self):
        for unsafe in (resources(22, 4), resources(4, 5), resources(4), resources(4, 0)):
            with self.assertRaises(ValueError):
                d14.workers(resources(22), unsafe)

    def test_select_one_processor_per_physical_core(self):
        host = resources(8)
        host["cores"][1][2] = 0
        self.assertEqual(d14.proposed_limits(host), {"cpuset": "0,2,3,4", "cpus": 4})
        with self.assertRaises(ValueError):
            d14.workers(host, dict(host, quotas=[4], cores=host["cores"][:4]))


class TestLogs(unittest.TestCase):
    def test_exploratory_warmups_and_scaling(self):
        result = d14.reduce_samples(fixture(allocated=4))
        self.assertFalse(result["decision_eligible"])
        self.assertEqual(result["skipped_threads"], [])
        self.assertEqual(result["comparisons"]["1v2"]["speedup"], 2)
        self.assertEqual(result["comparisons"]["1v4"]["efficiency"], 1)
        self.assertEqual(result["comparisons"]["1v4"]["candidate"]["under_2_s"], 1)
        self.assertEqual(d14.reduce_samples(fixture(allocated=1))["skipped_threads"], [2, 4])

    def test_dedicated_and_shared(self):
        rows = fixture(20, candidate=2, dedicated=True)
        for row in rows:
            if row["pair"]:
                row["cpu_s"] = row["pair"]
        result = d14.reduce_samples(rows)
        self.assertTrue(result["decision_eligible"])
        self.assertEqual(result["comparisons"]["builds"]["base"]["metrics"]["cpu_s"],
                         {"median": 10.5, "p95": 19, "max": 20})
        self.assertFalse(d14.reduce_samples(fixture(20))["decision_eligible"])

    def test_shared_quota_allows_visible_siblings_without_qualification(self):
        rows = fixture(20)
        for row in rows:
            campaign = row["campaign"]
            host = campaign["host"]
            host["mode"] = "shared"
            host["cores"][1][2] = 0  # Two logical CPUs on the same core.
            campaign["container"] = dict(resources(22, 2), cores=host["cores"])
            campaign["shared_environment"] = d14.budget.allocate(range(22), [], 4, 1, 4, 1)["environment"]
        result = d14.reduce_samples(rows)
        self.assertFalse(result["decision_eligible"])
        self.assertEqual(result["skipped_threads"], [4])
        self.assertEqual(result["comparisons"]["1v2"]["speedup"], 2)
        for row in rows:
            row["campaign"]["dedicated"] = True
        with self.assertRaises(ValueError):
            d14.reduce_samples(rows)

    def test_shared_budget_is_verified_again_when_reducing(self):
        base = fixture()[0]["campaign"]
        base["host"]["mode"] = "shared"
        base["container"] = resources(22, 2)
        base["shared_environment"] = d14.budget.allocate(range(22), [], 4, 1, 4)["environment"]
        for path, replacement in (
            ("host.quotas", [3]), ("container.cpu", "other"), ("container.quotas", []),
            ("container.quotas", [2, 1.5]), ("container.quotas", [3]),
            ("container.cores", [[0, 0, 0]] * 22), ("shared_environment.GAZFLOW_CPU_SHARE", "2"),
            ("shared_environment.GAZFLOW_CPU_QUOTA", "3"), ("shared_environment.OMP_NUM_THREADS", "2"),
            ("shared_environment.RAYON_NUM_THREADS", "4"),
        ):
            with self.subTest(path=path):
                campaign = deepcopy(base)
                key, field = path.split(".")
                campaign[key][field] = replacement
                with self.assertRaises(ValueError):
                    list(d14.schedule(campaign))
        del base["shared_environment"]
        with self.assertRaises(ValueError):
            list(d14.schedule(base))

    def test_shared_respects_lower_thread_ceiling_and_fractional_quota(self):
        for capacity, quota in ((22, 2), (1.5, .75)):
            rows = fixture(allocated=1)
            for row in rows:
                campaign = row["campaign"]
                campaign["host"].update(mode="shared", quotas=[capacity])
                campaign["container"] = resources(22, quota)
                campaign["shared_environment"] = d14.budget.allocate(range(22), [capacity], 4, 1, 1)["environment"]
            self.assertEqual(d14.reduce_samples(rows)["skipped_threads"], [2, 4])

    def test_reject_unsafe_or_identical_build_comparison(self):
        for requested in (4, 32):
            with self.assertRaises(ValueError):
                fixture(candidate=requested, allocated=2)
        rows = fixture(candidate=1)
        for row in rows:
            row["campaign"]["builds"]["candidate"] = "b" * 64
            row["binary"] = "b" * 64
        with self.assertRaises(ValueError):
            d14.reduce_samples(rows)

    def test_reject_incomplete_or_reordered(self):
        rows = fixture(20)
        short = fixture()
        for row in short:
            row["campaign"]["dedicated"] = True
        for bad in ([], rows[:-1], rows[:-2], rows + rows[-2:], rows[::-1], short):
            with self.assertRaises(ValueError):
                d14.reduce_samples(bad)

    def test_reject_drift_and_invalid_measurements(self):
        for path, replacement in (
            ("campaign.container.cpu", "other"), ("campaign.container.cores", [[0, 0, 0]]),
            ("campaign.container.quotas", [1]), ("campaign.dedicated", True),
            ("campaign.settings.OMP_NUM_THREADS", "2"), ("campaign.started_ns", 12),
            ("pair", 0), ("binary", "0" * 64), ("arm", "base"), ("cpu_s", float("nan")),
            ("peak_rss_kib", 0), ("record.rayon_threads", 1), ("record.worker_budget", 1),
            ("record.duration_ms", float("inf")), ("record.outcome", "within_budget"),
            ("record.dataset", "other"), ("record.conditions_hash", "1" * 64),
            ("record.detail.accepted_steps", 289), ("record.detail.linepack_balance_error_kg", .001),
            ("record.detail.timing.sample_bytes", 1), ("record.detail.timing.samples_sha256", "9" * 64),
            ("record.detail.timing.calls_ns.assembly", [0, 10]),
            ("record.detail.timing.calls_ns.history", [3, 10]),
            ("record.detail.timing.serialization_ms", -1),
        ):
            with self.subTest(path=path):
                rows = fixture()
                target = rows[2]
                *keys, field = path.split(".")
                for key in keys:
                    target = target[key]
                target[field] = replacement
                with self.assertRaises(ValueError):
                    d14.reduce_samples(rows)


@unittest.skipUnless(os.getenv("D14_BINARY"), "requires a compiled D14 bench")
class TestBinary(unittest.TestCase):
    def test_refuses_excessive_threads_before_study(self):
        for threads, workers, omp in [(32, 4, 1), (4, 2, 1), (3, 4, 1), (1, 1, 2)]:
            env = dict(os.environ, RAYON_NUM_THREADS=str(threads), GAZFLOW_D14_WORKERS=str(workers),
                       OMP_NUM_THREADS=str(omp), GAZFLOW_D14_STUDY="no_such_study")
            proc = subprocess.run([env["D14_BINARY"], "--bench"], env=env, text=True,
                                  capture_output=True, timeout=5)
            self.assertNotEqual(proc.returncode, 0)
            self.assertIn("D14 worker" if omp == 1 else "OMP_NUM_THREADS", proc.stderr)


if __name__ == "__main__":
    unittest.main()
