"""A short record or a change to the published per-regime metrics must fail the replay."""
from copy import deepcopy
import unittest

from verify_holdout import compare


class Replay(unittest.TestCase):
    def test_requires_full_coverage_and_each_published_detail(self):
        record = {"normal": {"runs": 1, "frames": 2, "missed": 1, "extra": 0}}
        expected = {"scenarios": 1, "slots": 2, "episodes": {"normal": {"missed": 1}}}
        compare(expected, record)
        for key in ("runs", "frames", "missed"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                changed = deepcopy(record)
                changed["normal"][key] += 1
                compare(expected, changed)
        with self.assertRaises(ValueError):
            compare(expected, {})
