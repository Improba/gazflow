"""Reproduce the external checks without changing the model or its masks."""
import json
import os
from pathlib import Path
import unittest

from diagnostic import D, read
from qureshi import observations, report


class Trials(unittest.TestCase):
    def test_scale_and_repeated_values(self):
        points = list(observations("reading"))
        self.assertEqual(len(points), 13)
        self.assertEqual(len({x.label for x in points}), 13)
        self.assertEqual((points[0].p, points[0].t), (11400, D("287.12")))
        self.assertEqual(points[-1].pressure, (D("4230.76"), D("4249.24")))
        self.assertEqual(points[-1].temperature, (D("278.405"), D("278.515")))

    def test_all_trials(self):
        data = read(Path(os.environ["E08_CACHE"]))
        measured = report(data)
        self.assertEqual(measured, json.loads(Path(__file__).with_name("qureshi.json").read_text()))
        for rows in measured["sensitivity"].values():
            covered = [x for x in rows if not x["outside"]]
            self.assertEqual(len(covered), 7)
            self.assertEqual(sum(r["touches_mask"] for r in covered), 4)
            self.assertEqual(
                [(x["row"], y["higher_pressure_row"], y["opposite_gap_k"])
                 for x in covered for y in x["inversions"]["569"]],
                [("Q2:4", "569:7", "0.095"), ("Q3:4", "569:7", "0.135")])
            self.assertTrue(all(not r["inversions"][k] for r in covered for k in ("446", "1006")))
            self.assertTrue(all(D(r["estimate_minus_observation_k"]) < 0 for r in covered))
