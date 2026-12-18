"""A refusal is a first-class result. A relabelled B is never a successful D."""
from pathlib import Path
import sys
import unittest

from group import PAIR, decode_c
from read import decode
from restart import C_CONTROLS, replay
from test_group import fake_log

DAT = AB = C = None


def as_d(raw):
    return raw.replace(b'"case": "C"', b'"case": "D"')


class Restart(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not DAT:
            raise unittest.SkipTest("provide DAT and the A/B and C logs")
        cls.ab, cls.c = AB.read_bytes(), C.read_bytes()
        cls.b, cls.data, cls.end = decode(cls.ab)["B"]
        begin, _, cls.error = decode_c(cls.c, cls.b)
        cls.header = dict(begin, warm_start_B_log_sha256=PAIR)

    def test_refusal_kept(self):
        raw = as_d(fake_log(self.header, {}, self.error))
        result = replay(DAT, self.ab, self.c, raw)
        self.assertFalse(result["restart_effect"] or result["group_effect"])
        self.assertEqual(result["restart"]["D"]["refusal"], result["C"]["refusal"])
        self.assertTrue(result["controlValve_28"]["B"]["direct_open"])
        self.assertLess(result["controlValve_28"]["B"]["exit_margin_pa"], 0)

    def test_wrong_seed_or_command(self):
        raw = as_d(fake_log(self.header, {}, self.error))
        for bad in (self.c, raw.replace(PAIR.encode(), b"a"*64),
                    raw.replace(C_CONTROLS.encode(), b"b"*64), raw+raw):
            with self.assertRaises(ValueError):
                decode_c(bad, self.b, warm_controls=C_CONTROLS)
        with self.assertRaises(ValueError):
            replay(DAT, self.ab, self.c+b"\n")

    def test_previous_solution_rejected(self):
        raw = as_d(fake_log(self.header, self.data, dict(self.end, case="C")))
        result = replay(DAT, self.ab, self.c, raw)
        self.assertFalse(result["restart_effect"] or result["group_effect"])
        self.assertTrue(result["controlValve_28"]["D"]["delivered"])
        self.assertLess(result["controlValve_28"]["D"]["valve_margins_pa"]["outlet"], 0)


if __name__ == "__main__":
    if len(sys.argv) == 4:
        DAT, AB, C = map(Path, sys.argv[1:])
        del sys.argv[1:]
    unittest.main()
