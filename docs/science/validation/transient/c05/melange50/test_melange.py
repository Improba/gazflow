"""Relecture sans le corpus externe des systèmes de la sonde et des verdicts."""
import unittest

from comparer import HERE, grid, read
from diagnostic import block


class TestMelange(unittest.TestCase):
    def test_rounding_can_remove_the_anchor(self):
        tiny = 2.0**-54
        nodes = [("sink_666", 1., 1., 0.), ("a", 1., 1., 0.)]
        edges = [("entry", "a", tiny, 1., tiny), ("a", "sink_666", 1., 1., 1.),
                 ("sink_666", "a", 1., 1., 1.)]
        result = block(nodes, edges)
        self.assertEqual(result["exact_response"], 1.)
        self.assertIsNone(result["rounded_matrix_response"])
        for bad in (edges[1:], edges + [("other", "a", tiny, 1., tiny)], edges[:-1]):
            with self.assertRaises(ValueError):
                block(nodes, bad)
        with self.assertRaises(ValueError):
            block([nodes[0], ("a", 1., 1., tiny)], edges)

    def test_recorded_coefficients(self):
        records = read(HERE / "diagnostic.json")
        archive = {row["delta_pa"]: row for row in grid(HERE.parent / "nomination50/pression.json")}
        self.assertEqual(set(records), {"-20000", "-22500", "-45000"})
        for delta, record in records.items():
            sample = block(record.pop("nodes"), record.pop("edges"))
            self.assertEqual(record.pop("reason"), archive[int(delta)].get("refusal"))
            self.assertGreater(record.pop("iteration"), 0)
            self.assertEqual(sample, record)
            self.assertEqual(sample["exact_response"], 1.)
            if delta == "-45000":
                self.assertTrue(0 < sample["rounded_matrix_response"] < 1)
            else:
                self.assertLess(sample["rounded_matrix_response"], 0)

    def test_grid(self):
        rows = read(HERE / "resultats.json")["rows"]
        archive = grid(HERE.parent / "nomination50/pression.json")
        self.assertEqual(len(rows), len(archive))
        self.assertEqual(sum(r["audit"] is not None for r in rows), 6)
        for before, row in zip(archive, rows):
            self.assertEqual(row["delta_pa"], before["delta_pa"])
            self.assertEqual(row["previous_refusal"], before.get("refusal"))
            self.assertRegex(row["result_sha256"], r"^[0-9a-f]{64}$")
            self.assertEqual(bool(row["audit"]), bool(row["previous_refusal"]))
            after = row["audit"] or before
            self.assertEqual(after["delta_pa"], row["delta_pa"])
            self.assertFalse(after["technical"] or after["stations"])
            if after["delta_pa"] == -100000:
                self.assertFalse(after["accepted"])
                self.assertEqual(after["adjusted"], {"/pressure_bounds_pa_abs/min": 6})
                self.assertLess(after["p309_pa"], 5001325.)
                self.assertEqual(after["original"], 45)
            else:
                self.assertTrue(after["accepted"])
                self.assertFalse(after["adjusted"])
                self.assertEqual(after["original"], 39)
