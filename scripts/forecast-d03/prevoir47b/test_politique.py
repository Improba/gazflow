from datetime import datetime
import unittest

from politique import HOUR, late, walk
from model import Observation


class PolitiqueTest(unittest.TestCase):
    def test_deadlines_inclusive(self):
        issue = datetime.fromisoformat("2023-12-13T10:00:00+00:00")
        self.assertFalse(late(issue, None, 1))
        self.assertFalse(late(issue, issue, 1))
        self.assertTrue(late(issue, issue - HOUR, 1))
        self.assertFalse(late(issue, issue - 23 * HOUR, 24))
        self.assertTrue(late(issue, issue - 24 * HOUR, 24))

    def test_future_receipt_keeps_gate_and_output(self):
        issue = datetime.fromisoformat("2023-12-13T10:00:00+00:00")
        visible = Observation(issue - 25 * HOUR, issue - 24 * HOUR, 314)
        future = Observation(issue - 5 * HOUR, issue + HOUR, 900)
        complete, receipt, delayed = next(walk([visible, future], [issue], 24))
        prefix, expected_receipt, expected_delay = next(walk([visible], [issue], 24))
        self.assertEqual((complete.predictions, receipt, delayed),
                         (prefix.predictions, expected_receipt, expected_delay))
        self.assertTrue(delayed)
        self.assertEqual(complete.predictions["robuste"], complete.predictions["secours47"])


if __name__ == "__main__":
    unittest.main()
