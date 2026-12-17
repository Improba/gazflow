"""Adversarial ledgers only. The binary is exercised separately by prefix.py."""
from copy import deepcopy
import unittest

import prefix as p
from test_campaign import report


def group(family, count, reuse):
    traces, work = [], []
    for i in range(count):
        skipped = 6 if reuse and i else 0
        traces.append({"accepted_times_s": [*range(10, 121, 10), 125, *range(130, 181, 10)],
                       "samples_sha256": p.digest(i), "prefix_samples_sha256": p.digest("cut"),
                       "prefix_balance_sha256": p.digest("early"), "final_balance_sha256": p.digest(i)})
        work.append({"inputs_sha256": p.digest(family), "checkpoint_sha256": p.digest([family]),
                     "accepted_steps": 19, "rejected_steps": 0, "history_json_bytes": 23000,
                     "solved_stages": 36 - 2*skipped, "reused_steps": skipped})
    return {"traces": traces, "work": work}


def logs():
    config = {"binary": "d"*64, "host": {"ids": [0], "quota": 1, "memory_limit": 1 << 30},
              "host_capacity": 4, "rounds": 2}
    rows = []
    for test, mode in p.order(2):
        bad = test in p.INVALID or test == "adaptive"
        key = p.digest(p.inputs(test))
        error = ("not an eligible C12 fixed hydraulic run" if test == "adaptive"
                 else "révision du préfixe ou paramètres C12 différents") if bad else ""
        rows.append({"test": test, "mode": mode, "cpu": 0, "wall_ns": 10**8, "cpu_s": .03,
                     "rss_kib": 1024, "peak_bytes": 1 << 20, "config": config, "exit": int(bad),
                     "error": error, "failure": None, "input_sha256": key,
                     "report": None if bad else {"input_sha256": key, "elapsed_ns": 10**7, "mode": mode,
                         "results": [report(name) for name in p.VARIANTS],
                         "evidence": [group(1, 14, mode == "reuse"), group(2, 2, mode == "reuse")]}})
    return rows


class TestPrefix(unittest.TestCase):
    def test_strict_separation_and_exact_work(self):
        data = p.summarize(logs())
        self.assertEqual(data["arms"]["reuse"]["reused"], 84)
        self.assertEqual(data["arms"]["full"]["solved"] - data["arms"]["reuse"]["solved"], 168)
        self.assertIsNone(data["accounts"]["strict"]["savings_eur"])

    def test_refuse_mutated_evidence(self):
        rows = logs()
        for collection, key, value in [
            ("traces", "samples_sha256", "9"*64), ("traces", "final_balance_sha256", "3"*64),
            ("traces", "prefix_samples_sha256", "a"*64), ("traces", "prefix_balance_sha256", "5"*64),
            ("traces", "accepted_times_s", [10]*19), ("work", "solved_stages", 28),
            ("work", "inputs_sha256", "f"*64), ("work", "checkpoint_sha256", "2"*64),
            ("work", "rejected_steps", 1), ("work", "reused_steps", 6),
        ]:
            changed = deepcopy(rows)
            changed[-1]["report"]["evidence"][0][collection][3][key] = value
            with self.assertRaises(ValueError, msg=key):
                p.summarize(changed)

    def test_refuse_lost_negative_control_or_result(self):
        rows = logs()
        for index, key, value in ((1, "exit", 0), (1, "error", "unexpected error"),
                                  (0, "failure", "timeout"), (-1, "cpu", 2),
                                  (-2, "input_sha256", "0"*64), (-1, "wall_ns", 30*10**9)):
            changed = deepcopy(rows)
            changed[index][key] = value
            with self.assertRaises(ValueError):
                p.summarize(changed)
        rows[-1]["report"]["results"][-1]["comparison"] = {"savings_eur": 99}
        with self.assertRaises(ValueError):
            p.summarize(rows)
        with self.assertRaises(ValueError):
            p.summarize(rows[:-1])
