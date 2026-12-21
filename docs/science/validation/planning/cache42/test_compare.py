"""Refuser une modification d'un seul octet ou un rejeu incomplet."""
from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest

from compare import compare


class ReplayTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)
        folder = self.path / "plans"
        folder.mkdir()
        self.step = b'{"event":"sample","p":1.0}\n'
        self.header = b'{"event":"initial","elapsed_s":0.1}\n'
        self.end = (b'{"event":"complete","steps":1,"stages":1,"runtime_s":2,'
                    b'"peak_kib":15000,"rejected":0,"reductions":[]}\n')
        (folder / "hold.jsonl").write_bytes(self.header + self.step + self.end)
        metrics = {"calls": 10, "hits": 9, "capacity": 4096, "entries": 1}
        (self.path / "hold.log").write_text(json.dumps(metrics))

    def check_replay(self, body):
        (self.path / "hold.jsonl").write_bytes(body)
        prior = dict(steps=1, samples_sha256=sha256(self.step).hexdigest())
        return compare(self.path, self.path, "hold", prior)

    def test_only_timings_and_memory_may_change(self):
        alternate = self.header.replace(b"0.1", b"1e-2") + self.step + self.end.replace(b"15000", b"15100")
        self.assertEqual(self.check_replay(alternate)["hit_fraction"], 0.9)
        for bad in [alternate.replace(b"1.0", b"1.00"), alternate.replace(b"initial", b"other"),
                    alternate.replace(b"complete", b"partial"), alternate + self.step]:
            with self.assertRaises(ValueError):
                self.check_replay(bad)
        with self.assertRaises(StopIteration):
            self.check_replay(self.header + self.step)


if __name__ == "__main__":
    unittest.main()
