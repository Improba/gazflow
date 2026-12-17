"""C12-135 synthetic process and audit tests, without a corpus or child processes."""
from copy import deepcopy
from io import BytesIO
import json
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import transport as t


def record(index, threads):
    return {"dataset": "GasLib-135", "study": "transient", "scenario": "published_flows",
            "rayon_threads": threads, "worker_budget": threads, "budget_ms": 2000,
            "duration_ms": 3000 if index else 1500, "outcome": "over_budget" if index else "within_budget",
            "network_hash": "e" * 64, "conditions_hash": "f" * 64,
            "input_hashes": {f"GasLib-135.{ext}": "d" * 64 for ext in ("net", "cs", "scn")},
            "station_commands": {str(i): {"command": "forced_bypass"} for i in range(29)},
            "pressure_boundaries": {"source_1": 6000000.0}, "mass_boundaries": 104,
            "detail": {"simulated_seconds": 86400, "accepted_steps": 288, "rejected_steps": 0,
                       "cells": 3533, "physical_pipes": 141, "implicit_stages": 1728,
                       "factorizations": 2, "accepted_mode_changes": 0,
                       "station_modes_at_end": {str(i): "bypass" for i in range(29)},
                       "max_local_balance_error_kg_s": 1e-12, "max_local_relative_imbalance": 1e-12,
                       "linepack_balance_error_kg": 1e-5, "initializer_ms": 20,
                       "terminal_state_hash": "c" * 64,
                       "timing": {"calls_ns": {key: [2, 20] for key in t.PHASES},
                                  "serialization_ms": 20, "sample_bytes": 100,
                                  "samples_sha256": str(index) * 64}}}


def ledger():
    ids = [0, 1, 3, 6]
    common = dict(host=dict(ids=ids, quota=4, memory_limit=12 << 30),
                  host_capacity=22, free_bytes=8 << 30, binary="a" * 64)
    rows = []
    for label, slots in t.schedules(common).items():
        masks = t.partitions(ids, slots)
        jobs = []
        for i, name in enumerate(t.CASES):
            mask = masks[i % slots]
            start = (i // slots) * 6 * 10**9 + i
            jobs.append(dict(name=name, slot=i % slots, affinity=mask, observed_affinity=mask,
                             config=t.config(name, len(mask)), start_ns=start, end_ns=start+5*10**9,
                             pid=20+i, cpu_s=3, rss_kib=42000, status=int(i > 0),
                             stdout=json.dumps(record(i, len(mask))), stderr=""))
        rows.append(dict(common=deepcopy(common), policy=label, slots=slots, jobs=jobs,
                         elapsed_ns=jobs[-1]["end_ns"], sampled_cgroup_peak_bytes=1 << 30))
    return rows


class Transport(unittest.TestCase):
    def test_schedule_and_equal_variants(self):
        rows = ledger()
        summary = t.summarize(rows)
        self.assertEqual(list(summary["policies"]), ["1x4", "2x2", "4x1", "auto"])
        for policy in summary["policies"].values():
            self.assertEqual(policy["under_2s"], 1)
            self.assertEqual(policy["slots"] * policy["threads"], 4)
        self.assertEqual(summary["policies"]["1x4"]["wait_p95_s"], 18.000000003)
        common = rows[0]["common"]
        common["free_bytes"] = (2 << 30) + t.RESERVE
        self.assertEqual(t.schedules(common), {"1x4": 1, "2x2": 2, "auto": 2})
        for bad in (dict(host_capacity=6), dict(free_bytes=1 << 30)):
            with self.assertRaises(ValueError):
                t.schedules(dict(common, **bad))

    def test_reject_incomplete_policy_status_overlap_or_drift(self):
        rows = ledger()
        with self.assertRaises(ValueError):
            t.summarize(rows[:-1])
        for key, bad in [("status", 0), ("name", "hourly"), ("observed_affinity", [0]),
                         ("config", {}), ("start_ns", 1), ("cpu_s", 0), ("rss_kib", 0)]:
            data = deepcopy(rows)
            data[0]["jobs"][1][key] = bad
            with self.assertRaises(ValueError, msg=key):
                t.summarize(data)
        for key, bad in [("binary", "b"*64), ("host_capacity", 18)]:
            data = deepcopy(rows)
            data[1]["common"][key] = bad
            with self.assertRaises(ValueError, msg=key):
                t.summarize(data)
        rows[-1]["failure"] = "interrupted"
        with self.assertRaises(ValueError):
            t.summarize(rows)

    def test_reject_wrong_input_trajectory_diagnostics_or_rayon(self):
        for path, bad in [(("input_hashes", "GasLib-135.scn"), "b"*64),
                          (("detail", "timing", "samples_sha256"), "d"*64),
                          (("detail", "linepack_balance_error_kg"), .001),
                          (("detail", "simulated_seconds"), 86000),
                          (("detail", "timing", "calls_ns", "results"), [4, 200]),
                          (("rayon_threads",), 4), (("outcome",), "failed")]:
            rows = ledger()
            job = rows[-1]["jobs"][2]
            record = data = json.loads(job["stdout"])
            for part in path[:-1]:
                data = data[part]
            data[path[-1]] = bad
            job["stdout"] = json.dumps(record)
            with self.assertRaises(ValueError, msg=path):
                t.summarize(rows)

    def test_interrupt_stops_reaps_and_keeps_raw_outputs(self):
        row = ledger()[1]
        host = row["common"]["host"]
        child = Mock(pid=1337)
        usage = SimpleNamespace(ru_utime=.1, ru_stime=.05, ru_maxrss=120)
        output, errors = BytesIO(b"prefix"), BytesIO(b"abort")
        with patch.object(t, "memory", return_value=0), patch.object(t, "resources", return_value=host), \
                patch.object(t.os, "sched_getaffinity", return_value={0, 1}), \
                patch.object(t, "launch", side_effect=[(child, output, errors), KeyboardInterrupt()]), \
                patch.object(t.os, "kill") as kill, patch.object(t.os, "wait4", return_value=(1337, 9, usage)) as wait:
            with self.assertRaises(KeyboardInterrupt):
                t.execute("unused", row, [])
        kill.assert_called_once_with(1337, 9)
        wait.assert_called_once_with(1337, 0)
        self.assertEqual(len(row["jobs"]), 1)
        job = row["jobs"][0]
        self.assertEqual((job["status"], job["stdout"], job["stderr"]), (-9, "prefix", "abort"))
        self.assertTrue(output.closed and errors.closed)

    def test_scrub_d14_variables_and_pin_before_exec(self):
        with patch.dict(t.os.environ, GAZFLOW_D14_ESTIMATOR="embedded", GAZFLOW_D14_DUMP="stale"), \
                patch.object(t.subprocess, "Popen") as start, patch.object(t.os, "sched_setaffinity") as pin, \
                patch.object(t.os, "sched_getaffinity", return_value={3, 6}):
            _, output, errors = t.launch("unused", "half-hourly", [3, 6])
            output.close()
            errors.close()
            args = start.call_args.kwargs
            args["preexec_fn"]()
            pin.assert_called_once_with(0, [3, 6])
            self.assertNotIn("GAZFLOW_D14_DUMP", args["env"])
            self.assertNotIn("GAZFLOW_D14_ESTIMATOR", args["env"])
            self.assertEqual(args["env"]["RAYON_NUM_THREADS"], "2")
            self.assertEqual(args["env"]["GAZFLOW_D14_WORKERS"], "2")
            self.assertEqual(args["env"]["GAZFLOW_D14_OUTPUT_EVERY"], "1800")
            self.assertTrue(all(args["env"][key] == "1" for key in t.budget.NATIVE))
