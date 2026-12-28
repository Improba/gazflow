"""Tester budget, isolement des calculs et ordre de publication sans simuler 24 h."""
from contextlib import ExitStack, redirect_stdout
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from froid62 import ColdPair, bank, budget, worker


class FakeDay:
    """Finir le calcul fin en premier pour vérifier qu'il reste privé."""
    def __init__(self, args, **kwargs):
        self.pid = None
        self.returncode = 0
        self.stdout = io.StringIO()
        cpu, _, _, actions, path, grid = args[-6:]
        self.path = Path(path)
        self.path.write_text(grid)
        digest = bank.fingerprint(json.loads(Path(actions).read_bytes()))
        self.data = dict(cpu=int(cpu), grid_s=float(grid), program_sha256=digest,
                         started=101., ended=103. if float(grid) == 75 else 102.)

    def wait(self):
        self.stdout = io.StringIO(json.dumps(self.data))
        return self.returncode

    def poll(self):
        return self.returncode


class ColdTests(unittest.TestCase):
    def setUp(self):
        self.env = dict(GAZFLOW_CPU_HOST_CAPACITY="22", GAZFLOW_CPU_QUOTA="2",
                        GAZFLOW_MAX_CONCURRENT_SIMULATIONS="2", GAZFLOW_MAX_THREADS="2",
                        RAYON_NUM_THREADS="2", OMP_NUM_THREADS="1", MKL_NUM_THREADS="1",
                        OPENBLAS_NUM_THREADS="1")
        self.request = dict(history=[dict(delta_pa=-3)], fine_step_s=37.5)
        self.program = [dict(delta_kg_s={}, delta_pa=-3)]
        self.confirm = dict(reason=None, candidate=0,
                            next=dict(stage="confirmation", delta_pa=-3, max_step_s=75))
        self.fine = dict(reason=None, candidate=0,
                         next=dict(stage="fine", delta_pa=-3, max_step_s=37.5))

    def test_parallel_campaign_reproduces_the_serial_evidence(self):
        here = Path(__file__).resolve().parent
        serial = json.loads((here / "registre62.json").read_bytes())
        pair = json.loads((here / "parallele62.json").read_bytes())
        self.assertTrue(pair["qualified"] and pair["matches_stock60"])
        for key in ("request", "decision", "computed_steps", "reused_steps", "solved_stages"):
            self.assertEqual(pair[key], serial[key])
        self.assertEqual(list(pair["runs"]), list(serial["runs"]))
        for name, run in pair["runs"].items():
            old = serial["runs"][name]
            self.assertEqual(run.keys(), old.keys())
            for key in run.keys() - {"sha256", "elapsed_s", "peak_rss_kib"}:
                self.assertEqual(run[key], old[key], (name, key))
        self.assertEqual(pair["executables"]["stock60"], serial["executables"]["stock60"])
        for binary in ("sources59", "reprise62"):
            self.assertNotEqual(pair["executables"][binary], serial["executables"][binary])

        plan = json.loads((here.parent / "isolement55/1590act.json").read_bytes())
        selected = pair["request"]["history"][pair["decision"]["candidate"]]
        plan[-1]["delta_pa"] = selected["delta_pa"]
        checks = pair["parallel_verification"]
        timings = checks["runs"]
        self.assertEqual(list(timings), ["confirmation", "fine"])
        self.assertEqual(len({t["cpu"] for t in timings.values()}), 2)
        for stage, name, grid in (("confirmation", "06-confirmation", 75), ("fine", "07-fine", 37.5)):
            timing = timings[stage]
            self.assertEqual(timing["grid_s"], grid)
            self.assertEqual(timing["program_sha256"], bank.fingerprint(plan))
            self.assertGreaterEqual(timing["started"], 0)
            self.assertGreater(timing["ended"] - timing["started"], pair["runs"][name]["elapsed_s"])
        end = min(t["ended"] for t in timings.values())
        start = max(t["started"] for t in timings.values())
        self.assertGreater(end, start)
        self.assertAlmostEqual(checks["overlap_s"], end - start)
        total = sum(r["elapsed_s"] for r in pair["runs"].values())
        self.assertAlmostEqual(pair["integration_s"], total)
        self.assertGreaterEqual(pair["wall_s"], total - checks["overlap_s"])
        self.assertLess(pair["wall_s"], 3600)
        self.assertGreater(serial["wall_s"], 3600)

    def test_budget_guards_actual_quota_affinity_and_thread_limits(self):
        with patch.dict(os.environ, self.env, clear=True), \
             patch("os.sched_getaffinity", return_value={1, 6}) as ids, \
             patch.object(Path, "read_text", return_value="200000 100000") as quota:
            self.assertEqual(budget(), [1, 6])
            for k in self.env:
                with self.subTest(field=k), patch.dict(os.environ, {k: "3"}), self.assertRaises(ValueError):
                    budget()
            for limit in ("max 100000", "100000 100000", "300000 100000"):
                quota.return_value = limit
                with self.assertRaises(ValueError):
                    budget()
            quota.return_value = "200000 100000"
            ids.return_value = {1}
            with self.assertRaises(ValueError):
                budget()

    def test_worker_confines_one_cold_invocation(self):
        with tempfile.TemporaryDirectory() as name, patch.dict(os.environ, self.env), \
             patch("os.sched_setaffinity") as pin, patch("os.sched_getaffinity", return_value={6}), \
             patch("froid62.replay") as run, redirect_stdout(io.StringIO()) as out:
            actions = Path(name) / "actions.json"
            actions.write_text(json.dumps(self.program))
            def check(*args):
                for key in ("GAZFLOW_MAX_CONCURRENT_SIMULATIONS", "GAZFLOW_MAX_THREADS",
                            "RAYON_NUM_THREADS", "OMP_NUM_THREADS"):
                    self.assertEqual(os.environ[key], "1")
            run.side_effect = check
            worker(6, "cold", name, actions, "result", 37.5)
            pin.assert_called_once_with(0, {6})
            run.assert_called_once_with("cold", name, self.program, "result", 37.5)
            self.assertEqual(json.loads(out.getvalue())["cpu"], 6)

    def launch(self, stack, directory, decision=None):
        with patch("froid62.budget", return_value=[1, 6]), \
             patch("froid62.subprocess.Popen", side_effect=FakeDay), \
             patch("froid62.time.monotonic", return_value=100.):
            return ColdPair(stack, [1, 6], "cold", directory, self.program,
                            decision or self.confirm, self.request)

    def test_authorize_one_result_at_a_time(self):
        with tempfile.TemporaryDirectory() as name, ExitStack() as stack:
            root = Path(name)
            with self.assertRaises(ValueError):
                self.launch(stack, root, self.fine)
            pair = self.launch(stack, root)
            with self.assertRaises(ValueError):
                pair.publish(self.fine, self.program, root / "fine")
            self.assertFalse((root / "fine").exists())
            pair.publish(self.confirm, self.program, root / "confirmation")
            for command in (dict(self.fine, reason="refus"), self.confirm,
                            dict(self.fine, candidate=1),
                            dict(self.fine, next=dict(self.fine["next"], delta_pa=-2)),
                            dict(self.fine, next=dict(self.fine["next"], max_step_s=50))):
                with self.assertRaises(ValueError):
                    pair.publish(command, self.program, root / "fine")
            with self.assertRaises(ValueError):
                pair.publish(self.fine, [dict(delta_pa=-3)], root / "fine")
            self.assertFalse((root / "fine").exists())
            pair.publish(self.fine, self.program, root / "fine")
            self.assertEqual((root / "fine").read_text(), "37.5")
            self.assertEqual(pair.evidence()["overlap_s"], 1.)
            with self.assertRaises(ValueError):
                pair.publish(self.fine, self.program, root / "again")

    def test_failed_confirmation_discards_the_anticipated_result(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            with ExitStack() as stack:
                pair = self.launch(stack, root)
                pair.jobs["confirmation"][0].returncode = 1
                with self.assertRaises(ValueError):
                    pair.publish(self.confirm, self.program, root / "confirmation")
                with self.assertRaises(ValueError):
                    pair.evidence()
            self.assertEqual(list(root.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
