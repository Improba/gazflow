"""Small deterministic tests without Docker, real sockets or changes to CPU affinity."""
from contextlib import contextmanager
import errno
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import budget
import check_clients


class TestBudget(unittest.TestCase):
    def test_two_commands_share_the_cap_without_a_cpuset(self):
        for count, shares in ((1, (.5,)), (2, (1,)), (4, (1, 1)), (6, (2, 1)), (22, (2, 2)), (32, (2, 2))):
            ids = list(range(count))
            self.assertEqual(budget.shares(count), shares)
            self.assertEqual(sum(shares), budget.allocation(count))
            for part, quota in enumerate(shares):
                plan = budget.allocate(ids, [], 32, 32, 32, part)
                self.assertEqual(plan["cpus"], quota)
                self.assertNotIn("cpuset", plan)
                env = plan["environment"]
                self.assertNotIn("GAZFLOW_CPU_AFFINITY", env)
                self.assertEqual(env["GAZFLOW_CPU_HOST_CAPACITY"], str(count))
                self.assertLessEqual(int(env["RAYON_NUM_THREADS"]) *
                                     int(env["GAZFLOW_MAX_CONCURRENT_SIMULATIONS"]), max(1, quota))
                budget.verify(ids, [quota], env)
            with self.assertRaises(ValueError):
                budget.allocate(ids, [], 32, 32, 32, len(shares))
        plan = budget.allocate(list(range(22)), [], 1, 2, 32)
        self.assertEqual(plan["cpus"], 1)
        self.assertEqual(plan["environment"]["RAYON_NUM_THREADS"], "1")
        self.assertEqual(plan["environment"]["GAZFLOW_MAX_CONCURRENT_SIMULATIONS"], "1")

    def test_maximum_only_reduces_the_quota_and_all_worker_groups(self):
        ids = list(range(32))
        for value, expected in [(None, 2), ("  ", 2), ("32", 2), (" 1 ", 1)]:
            plan = budget.allocate(ids, [], 32, 32, 32, maximum=value)
            self.assertEqual(plan["cpus"], expected)
            env = plan["environment"]
            self.assertEqual(env["CARGO_BUILD_JOBS"], str(expected))
            self.assertEqual(env["GAZFLOW_MAX_CONCURRENT_SIMULATIONS"], str(expected))
            self.assertEqual(env["RAYON_NUM_THREADS"], "1")
            budget.verify(ids, [expected], dict(env, GAZFLOW_MAX_THREADS=value))
        for value in ["0", "-1", "3.5", "all", "1_0", "++1"]:
            with self.assertRaises(ValueError):
                budget.allocate(ids, [], 32, 32, 32, maximum=value)
        env = budget.allocate(ids, [], 32, 2, 32)["environment"]
        with self.assertRaises(ValueError):
            budget.verify(ids, [2], dict(env, GAZFLOW_MAX_THREADS="1"))
        with self.assertRaises(ValueError):
            budget.allocate(ids, [float("nan")], 32, 2, 32)

    def test_benchmark_cap_applies_even_to_baseline_builds(self):
        with (patch.object(budget.sys, "platform", "linux"),
              patch.object(budget.Path, "is_file", return_value=True),
              patch.object(budget, "observe", return_value=(list(range(32)), [])) as observe):
            self.assertEqual(budget.benchmark_threads(32, "32"), 4)
            self.assertEqual(budget.benchmark_threads(2, "1"), 1)
            self.assertEqual(budget.benchmark_threads(2, None), 2)
            observe.return_value = (list(range(32)), [3, 5])
            self.assertEqual(budget.benchmark_threads(32, None), 1)
            observe.return_value = (list(range(32)), [1.5])
            with self.assertRaises(ValueError):
                budget.benchmark_threads(32, None)
        with patch.object(budget.sys, "platform", "darwin"):
            self.assertEqual(budget.benchmark_threads(32, None), 1)

    def test_ancestor_and_local_reserve(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "worker").mkdir()
            (root / "cpu.max").write_text("125000 100000")
            (root / "worker/cpu.max").write_text("max 100000")
            limits = budget.quotas(root, "worker")
            self.assertEqual(limits, [1.25])
            plan = budget.allocate([0, 1, 2, 3], limits, 4, 2, 4)
            self.assertEqual(plan["cpus"], .625)
            budget.verify([0], [.625], plan["environment"])
            for bad in ["0 100000", "max 0", "nan 100000", "100", "50000 100000 2"]:
                (root / "worker/cpu.max").write_text(bad)
                with self.assertRaises(ValueError):
                    budget.quotas(root, "worker")
            with self.assertRaises(ValueError):
                budget.quotas(root, "../other")

    def test_incomplete_or_unbounded_container_is_refused(self):
        ids = list(range(22))
        env = budget.allocate(ids, [], 2, 2, 4)["environment"]
        for cpus, limits in [(ids, []), (ids, [4]), ([0], [2]), (ids, [2, .5])]:
            with self.assertRaises(ValueError):
                budget.verify(cpus, limits, env)
        for setting in ["OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS",
                        "RAYON_NUM_THREADS", "GAZFLOW_MAX_CONCURRENT_SIMULATIONS",
                        "CARGO_BUILD_JOBS", "RUST_TEST_THREADS"]:
            with self.assertRaises(ValueError):
                budget.verify(ids, [2], {**env, setting: "32"})
        with self.assertRaises(ValueError):
            budget.verify(ids, [4], {**env, "GAZFLOW_CPU_QUOTA": "4"})
        with self.assertRaises(ValueError):
            budget.allocate(ids, [.019], 1, 1, 1)

    def test_independent_names_no_third_share_and_no_retry_on_job_error(self):
        active = set()

        @contextmanager
        def fake_socket(_):
            class Lock:
                def bind(self, name):
                    if name in active:
                        raise OSError(errno.EADDRINUSE, "busy")
                    self.name = name
                    active.add(name)

            lock = Lock()
            try:
                yield lock
            finally:
                if hasattr(lock, "name"):
                    active.remove(lock.name)

        with patch.object(budget.socket, "socket", fake_socket):
            with budget.available_share(22) as (first, name):
                self.assertEqual(first, 0)
                with self.assertRaises(ValueError):
                    with budget.available_share(2):
                        self.fail("no second worker under this budget")
                with budget.available_share(22) as (second, other):
                    self.assertEqual(second, 1)
                    self.assertNotEqual(name, other)
                    with self.assertRaises(ValueError):
                        with budget.available_share(22):
                            self.fail("third worker")
                with self.assertRaises(OSError):
                    with budget.available_share(22):
                        raise OSError(errno.EADDRINUSE, "service port in use")
            with budget.available_share(22) as again:
                self.assertEqual(again, (first, name))

    def test_clients_verify_runtime_pools_and_keep_the_inherited_mask(self):
        ids = list(range(22))
        env = budget.allocate(ids, [], 4, 2, 32)["environment"]
        line = 'Budget CPU vérifié workers=2 slots=2 \x1b[3mrayon\x1b[0m=1 affinity_count=22 mode="quota"'
        verify = check_clients.verified_budget
        self.assertEqual(verify(ids, [2], set(ids), line, env), 2)
        manual = {"GAZFLOW_CPU_HOST_CAPACITY": "22", "GAZFLOW_MAX_THREADS": "1"}
        capped = line.replace("workers=2 slots=2", "workers=1 slots=1")
        self.assertEqual(verify(ids, [2], set(ids), capped, manual), 2)
        with self.assertRaises(ValueError):
            verify(ids, [2], set(ids), line, manual)
        for limits, allowed, report in [([], set(ids), line), ([4], set(ids), line),
                                        ([2], {0, 1}, line), ([2], set(ids), line.replace("=1 ", "=10 "))]:
            with self.assertRaises(ValueError):
                verify(ids, limits, allowed, report, env)

    def test_compose_uses_the_selected_name_and_never_retries(self):
        from contextlib import nullcontext, redirect_stderr
        from io import StringIO
        import json

        with (patch.object(budget, "observe", return_value=(list(range(32)), [])),
              patch.object(budget, "available_share", return_value=nullcontext((1, "second"))),
              patch.object(budget.subprocess, "check_output",
                           return_value=b'{"services":{"back":{"image":"local","environment":{"GAZFLOW_MAX_THREADS":"1"}}}}'),
              patch.object(budget.subprocess, "run") as run,
              patch.object(budget.sys, "argv", ["budget.py", "--", "test"]),
              redirect_stderr(StringIO())):
            run.return_value.returncode = 17
            self.assertEqual(budget.main(), 17)
            self.assertEqual(run.call_count, 2)  # Image inspection and one command.
            command = run.call_args.args[0]
            self.assertEqual(command[command.index("--name") + 1], "second")
            plan = json.loads(run.call_args.kwargs["input"])["services"]["back"]
            self.assertEqual(plan["cpus"], 1)
            self.assertEqual(plan["environment"]["GAZFLOW_CPU_SHARE"], "1")
            self.assertNotIn("cpuset", plan)
