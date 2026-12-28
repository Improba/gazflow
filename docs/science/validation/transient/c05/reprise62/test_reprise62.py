"""Contrôles du contrat de rejeu, sans grands fichiers de calcul."""
import io
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from regler62 import FREEZE, PREFIX, ExitStack, replay, start, stream, verify_work


class ReplayTests(unittest.TestCase):
    def setUp(self):
        self.day = dict(report=dict(accepted=PREFIX+1, stages=2255, rejected=1),
                        steps=[{}] * (PREFIX-2) + [dict(t_s=FREEZE-30), dict(t_s=FREEZE),
                                                  dict(t_s=FREEZE+60)])
        self.point = dict(accepted=PREFIX, rejected=1, time_s=FREEZE, last_step_s=30,
                          proposed_s=60, stages=2253, sha256="d"*64)
        self.base = dict(reused_steps=0, solved_stages=2255,
                         checkpoint=self.point, inputs_sha256="b"*64)
        self.trial = dict(self.base, reused_steps=PREFIX, solved_stages=2)

    def test_accounting_and_cold_fallback(self):
        self.assertEqual(verify_work("baseline", self.day, self.base, self.base), (0, 2255))
        for stage in ("probe", "proposal"):
            self.assertEqual(verify_work(stage, self.day, self.trial, self.base), (PREFIX, 2))
            fallback = dict(self.base, checkpoint=None, inputs_sha256=None)
            self.assertEqual(verify_work(stage, self.day, fallback, self.base), (0, 2255))
        for stage in ("confirmation", "fine"):
            self.assertEqual(verify_work(stage, self.day, None, self.base), (0, 2255))
            for invalid in (self.base, self.trial):
                with self.assertRaises(ValueError):
                    verify_work(stage, self.day, invalid, self.base)
        with self.assertRaises(ValueError):
            verify_work("baseline", self.day, self.trial, self.base)

    def test_checkpoint_and_observations_are_bound(self):
        for changed in (dict(inputs_sha256="a"*64), dict(checkpoint=None), dict(solved_stages=3),
                        dict(reused_steps=PREFIX-1), dict(reused_steps=0),
                        dict(checkpoint=dict(self.point, proposed_s=75)),
                        dict(checkpoint=dict(self.point, time_s=0)),
                        dict(checkpoint=dict(self.point, last_step_s=60)),
                        dict(checkpoint=dict(self.point, sha256="a"*64))):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                verify_work("proposal", self.day, dict(self.trial, **changed), self.base)
        self.day["steps"][PREFIX-1]["t_s"] -= 1
        with self.assertRaises(ValueError):
            verify_work("proposal", self.day, self.trial, self.base)

    def test_published_campaign_keeps_the_cold_witnesses(self):
        here = Path(__file__).resolve().parent
        previous = json.loads((here.parent / "pilotage60/stock.json").read_bytes())
        replayed = json.loads((here / "registre62.json").read_bytes())
        self.assertEqual(replayed["request"], previous["request"])
        self.assertEqual(replayed["decision"], previous["decision"])
        self.assertTrue(replayed["matches_stock60"] and replayed["qualified"])
        runs = replayed["runs"]
        self.assertEqual(list(runs), list(previous["runs"]))
        base = runs["base75"]["work"]
        self.assertEqual(replayed["reused_steps"], 5 * PREFIX)
        self.assertEqual(replayed["computed_steps"], 4948)
        self.assertEqual(replayed["solved_stages"], 9948)
        self.assertAlmostEqual(replayed["integration_s"], sum(r["elapsed_s"] for r in runs.values()))
        self.assertGreater(replayed["wall_s"], replayed["integration_s"])
        self.assertEqual(len(set(replayed["executables"].values())), 3)
        for i, (name, row) in enumerate(runs.items()):
            old = previous["runs"][name]
            for field in ("observed_steps", "rejected", "hourly_nodes_checked",
                          "flow_samples_checked", "schedule"):
                self.assertEqual(row[field], old[field])
            self.assertLessEqual(row["balance_kg"], 1e-7)
            self.assertEqual(row["reused_steps"], PREFIX if 1 <= i <= 5 else 0)
            if i < 6:
                work = row["work"]
                self.assertEqual(work["checkpoint"], base["checkpoint"])
                self.assertEqual(work["inputs_sha256"], base["inputs_sha256"])
                self.assertEqual(work["reused_steps"], row["reused_steps"])
                self.assertEqual(work["solved_stages"], row["solved_stages"])
                self.assertEqual(row["solved_stages"], 109 if i else 2371)
            else:
                self.assertIsNone(row["work"])
                self.assertEqual(row["solved_stages"], row["stages"])

    def test_command_lines_keep_the_nomination_and_cold_grids(self):
        def check(args, env, binary, grid):
            self.assertEqual(args[:3], [binary, "--nomination", "nomination_hot_1590.scn"])
            self.assertEqual(args[3:5], [root / "reference/s2/inputs" / name
                                       for name in ("i1590.json", "i1590-seed.json")])
            self.assertEqual(args[6:8], ["-", "jour-strict"])
            self.assertEqual(float(env["PAS_MAX"]), grid)
            self.assertEqual(env["CLASSES"], "intermediaire")
            self.assertEqual(env["STOCKAGE"], "thermal_relaxation")

        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            with ExitStack() as stack, patch("subprocess.Popen") as popen:
                start(stack, "reprise62", root, [])
                args, kw = popen.call_args
                check(args[0], kw["env"], "reprise62", 75)
            for grid in (75., 37.5):
                with patch("subprocess.run") as run, patch("os.link"):
                    replay("sources59", root, [], root / "day.json", grid)
                    args, kw = run.call_args
                    check(args[0], kw["env"], "sources59", grid)

    def test_each_trace_survives_the_next_write(self):
        with tempfile.TemporaryDirectory() as root:
            out = Path(root) / "day.json"
            proc = SimpleNamespace(stdin=io.StringIO(), stdout=io.StringIO("ready\nready\n"))
            first, second = out.with_name("base.json"), out.with_name("probe.json")
            out.write_text("first")
            stream((proc, out), True, [1], first)
            self.assertFalse(out.exists())
            out.write_text("second")
            stream((proc, out), False, [2], second)
            self.assertEqual([first.read_text(), second.read_text()], ["first", "second"])
            self.assertEqual(json.loads(proc.stdin.getvalue()), [2])
            with self.assertRaises(ValueError):
                stream((proc, out), False, [3], out.with_name("missing.json"))


if __name__ == "__main__":
    unittest.main()
