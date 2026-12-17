"""Private cgroup and process mocks only. Never change CPU affinity."""
import json
from unittest import TestCase
from unittest.mock import patch

import campaign as c
import prefix as p
from test_campaign import ledger
from test_prefix import logs


def shared_host():
    return {"mode": "functional", "ids": list(range(22)), "quota": 1, "memory_limit": 1 << 30}


def functional_plans():
    row = ledger()[0]
    row.update(host=shared_host(), policy="1x1", free_bytes=1 << 29)
    for job in row["jobs"]:
        job.update(affinity=None, cpus=1)
    return [row, dict(row, policy="auto")]


def functional_prefix():
    rows = logs()
    for row in rows:
        row["config"]["host"] = shared_host()
        row["cpu"] = None
    return rows


class TestFunctional(TestCase):
    def test_summary_is_byte_stable_after_reading_the_canonical_journal(self):
        rows = functional_plans()
        replay = [json.loads(c.encode(row)) for row in rows]
        first = json.dumps(c.summarize(rows, functional=True), indent=2, allow_nan=False)
        again = json.dumps(c.summarize(replay, functional=True), indent=2, allow_nan=False)
        self.assertEqual(first, again)

    def test_quota_and_memory_required_even_with_a_wide_mask(self):
        plan = c.budget.allocate(list(range(22)), [], 1, 2, 4)
        with patch.dict(c.os.environ, plan["environment"], clear=True), \
                patch.object(c.budget, "observe") as observe, patch.object(c.Path, "read_text") as read:
            observe.return_value = (list(range(22)), [1])
            with self.assertRaises(ValueError):
                c.resources()
            read.side_effect = ["0::/", str(1 << 30)]
            self.assertEqual(c.resources(functional=True), shared_host())
            for quotas, paths in [([], []), ([2], []), ([1], ["0::/", "max"]),
                                  ([1], ["0::/other"]), ([1], ["0::/", str(c.RESERVE)])]:
                read.side_effect = paths
                observe.return_value = (list(range(22)), quotas)
                with self.assertRaises(ValueError):
                    c.resources(functional=True)

    def test_no_affinity_is_imposed_on_either_child(self):
        with patch.object(c.subprocess, "Popen") as start, patch.object(c.os, "sched_setaffinity") as pin:
            _, output = c.launch("plan", "reference", None)
            output.close()
            self.assertIsNone(start.call_args.kwargs.get("preexec_fn"))
            self.assertEqual(start.call_args.kwargs["env"]["RAYON_NUM_THREADS"], "1")
            start.side_effect = FileNotFoundError("binary")
            with patch.object(p, "memory", return_value=0), self.assertRaises(FileNotFoundError):
                p.execute("prefix", shared_host(), "ordinary", "ordinary")
            self.assertIsNone(start.call_args.kwargs.get("preexec_fn"))
            pin.assert_not_called()

    def test_functional_ledgers_are_separate_and_have_no_speed_claim(self):
        plans, prefix = functional_plans(), functional_prefix()
        for module, data, timed in [(c, plans, ledger()), (p, prefix, logs())]:
            with self.assertRaises(ValueError):
                module.summarize(data)
            with self.assertRaises(ValueError):
                module.summarize(timed, functional=True)
            result = module.summarize(data, functional=True)
            self.assertEqual(result["mode"], "functional")
            self.assertNotIn("policies", result)
            self.assertIsNone(result["accounts"]["strict"]["savings_eur"])
        self.assertNotIn("median_ms", result["arms"]["reuse"])
        self.assertEqual(result["arms"]["reuse"]["reused"], 84)
        self.assertEqual(result["negative_controls"], 6)

    def test_refuse_mutated_functional_evidence(self):
        for module, rows, path, value in [
            (c, functional_plans(), ("host", "quota"), 2),
            (c, functional_plans(), ("jobs", 0, "affinity"), [0]),
            (c, functional_plans(), ("sampled_cgroup_peak_bytes",), 1 << 30),
            (p, functional_prefix(), ("cpu",), 0),
            (p, functional_prefix(), ("failure",), "timeout"),
            (p, functional_prefix(), ("peak_bytes",), 1 << 30),
        ]:
            target = rows[0]
            for key in path[:-1]:
                target = target[key]
            target[path[-1]] = value
            with self.assertRaises(ValueError):
                module.summarize(rows, functional=True)
