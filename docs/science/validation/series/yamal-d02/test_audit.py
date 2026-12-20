"""Evaluator invariants without access to the original files."""
import unittest
from audit import TARGETS, observations


class EvaluatorTests(unittest.TestCase):
    def test_mask_is_permanent_and_first_date_is_hidden_too(self):
        sample = dict(pressure_pa_abs=[8.0e6]*122, mass_flow_kg_s=[400.]*122, time_s=1440)
        before = list(observations([sample]*60))
        for key in TARGETS:
            field = "pressure_pa_abs" if key[0] == "p" else "mass_flow_kg_s"
            sample[field][int(key[1:])] = 9999.
        self.assertEqual(before, list(observations([sample]*60)))
        self.assertEqual(len(before[24]["readings"]), 3)
        self.assertEqual(len(before[49]["readings"]), 4)
        self.assertGreater(before[29]["readings"]["p40"] - before[28]["readings"]["p40"], 74000)

    def test_commitment_changes_for_either_stream(self):
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from audit import commitment

        with TemporaryDirectory() as work:
            folder = Path(work)
            paths = [folder / f"{name}.jsonl" for name in ("observations", "predictions")]
            for path in paths:
                path.write_bytes(b"{}\n")
            baseline = commitment(folder)
            for path in paths:
                path.write_bytes(b'{"changed":true}\n')
                self.assertNotEqual(baseline, commitment(folder))
                path.write_bytes(b"{}\n")
            self.assertEqual(baseline, commitment(folder))
