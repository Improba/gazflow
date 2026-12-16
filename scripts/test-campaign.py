"""Client campaign contracts, run without an HTTP service."""
import io
import runpy
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

client = runpy.run_path(str(Path(__file__).with_name("gazflow-campaign.py")))


class Campaign(unittest.TestCase):
    def setUp(self):
        self.job = {
            "id": "test", "status": "completed", "block_count": 2,
            "result": {"accepted_step_count": 3, "last_accepted_time_s": 30, "status": "converged"},
        }
        self.pages = [
            {"id": "test", "blocks": [{"number": 1, "block": {"times_s": [10, 20], "outputs": []}}],
             "next_after": 1},
            {"id": "test", "blocks": [{"number": 2, "block": {"times_s": [30], "outputs": [{"time_s": 30}]}}],
             "next_after": None},
        ]

    def collect(self):
        collect = client["collect"]
        with patch.dict(collect.__globals__, {"fetch": lambda *args: self.pages.pop(0)}):
            out = io.StringIO()
            with redirect_stdout(out):
                status = collect("http://localhost", self.job)
        return status, out.getvalue().splitlines()

    def test_partial_run_returns_nonzero_with_complete_prefix(self):
        self.job["result"]["status"] = "not_converged"
        status, lines = self.collect()
        self.assertEqual(status, 2)
        self.assertEqual(len(lines), 3)
        self.assertIn("not_converged", lines[-1])

    def test_duplicate_time_across_pages(self):
        self.pages[-1]["blocks"][0]["block"]["times_s"] = [20]
        with self.assertRaises(ValueError):
            self.collect()

    def test_missing_last_page(self):
        self.pages[0]["next_after"] = None
        with self.assertRaises(ValueError):
            self.collect()

    def test_invalid_key_or_cursor(self):
        with self.assertRaises(ValueError):
            client["job_id"]("../other")
        self.pages[0]["next_after"] = 0
        with self.assertRaises(ValueError):
            self.collect()

    def test_each_frame_belongs_to_a_step(self):
        self.pages[-1]["blocks"][0]["block"]["outputs"][0]["time_s"] = 29
        with self.assertRaises(ValueError):
            self.collect()


if __name__ == "__main__":
    unittest.main()
