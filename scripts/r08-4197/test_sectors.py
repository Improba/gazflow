"""Small refusal tests using the final raw record, without another network solve."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

from sectors import audit, corpus, digest, parse, prepare, replay

EVIDENCE = None


class Sectors(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if EVIDENCE is None:
            raise unittest.SkipTest("supply DAT G_LOG OUTPUT to inspect a real sector run")
        dat, cls.baseline, cls.root = EVIDENCE
        cls.source = corpus(dat)
        cls.last = parse(cls.root/"sectors"/"sector.log", "S")
        cls.previous = parse(cls.root/"r56-16"/"sector.log", "S")

    def test_complete_replay(self):
        report = replay(self.source, self.baseline, self.root)
        self.assertEqual(len(report), 6)
        self.assertEqual(report["sectors"]["node_violations"], 545)
        self.assertEqual(report["sectors"]["pipe_violations"], 1570)

    def test_seed_uses_all_three_fields(self):
        original, _ = prepare(self.source, self.previous, 5)
        expected = self.last[0]["seed_sha256"]
        self.assertEqual(digest(original), expected)
        for key in ("p", "internal", "flow"):
            warm = deepcopy(original)
            if key == "internal":
                next(row for row in warm[key].values() if row)[0] += 1
            else:
                warm[key][min(warm[key])] += 1
            self.assertNotEqual(digest(warm), expected)

    def test_lost_reference_or_new_equipment_limit(self):
        for fault in ("gauge", "mode", "demand", "tolerance", "pressure"):
            with self.subTest(fault=fault):
                record = deepcopy(self.last)
                head, data, end = record
                if fault == "gauge":
                    end["floating_pa"].popitem()
                elif fault == "mode":
                    data["modes"]["controlValve_62"]["mode"] = "outside_technical_limits"
                elif fault == "demand":
                    data["injection"]["sink_461"] -= 1
                elif fault == "tolerance":
                    head["relative"] *= 2
                else:
                    data["p"]["sink_461"] = 1e6
                with self.assertRaises(ValueError):
                    audit(self.source, record, 5)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("test_sectors.py DAT G_LOG OUTPUT")
    EVIDENCE = tuple(map(Path,sys.argv[1:]))
    unittest.main(argv=[sys.argv[0]])
