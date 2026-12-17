"""Synthetic artefacts only. Never invoke rustc or execute a benchmark in these tests."""
import unittest

from verify import audit, proof, schedule


def code(wide):
    ty = "<2 x double>" if wide else "double"
    suffix = "pd" if wide else "sd"
    ir = "define void @continuity_batch() {\n"
    machine = "continuity_batch:\n"
    for op in ("add", "mul", "sub"):
        ir += f"  %x = f{op} {ty} %a, %b\n"
        machine += f"  {op}{suffix} %xmm0, %xmm1\n"
    return ir + "}\n", machine + "  .size continuity_batch, 1\n"


class Verify(unittest.TestCase):
    def test_require_ir_and_assembly_for_this_kernel_only(self):
        for wide in (False, True):
            ir, asm = code(wide)
            proof(ir, asm, wide)
            with self.assertRaises(ValueError):
                proof(ir, asm, not wide)
            with self.assertRaises(ValueError):
                proof(ir, code(not wide)[1], wide)
            with self.assertRaises(ValueError):
                proof(ir.replace("fsub", "fsub fast"), asm, wide)
            with self.assertRaises(ValueError):
                proof(ir.replace("continuity_batch", "different"), asm, wide)

    def test_missing_or_changed_validation(self):
        builds = dict(scalar="a"*64, auto="b"*64)
        rows = [dict(arm=arm, pair=pair, cpu=0, binary=builds[arm], results_sha256="f"*64,
                     repetitions=2000, cells=3533, elapsed_ns=100) for pair, arm in schedule()]
        self.assertEqual(len(audit(rows, builds)["auto"]["ns_per_cell"]), 4)
        with self.assertRaises(ValueError):
            audit(rows[:-1], builds)
        rows[0]["results_sha256"] = "e"*64
        with self.assertRaises(ValueError):
            audit(rows, builds)
