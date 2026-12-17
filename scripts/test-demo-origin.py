"""Contrôle du calendrier des études de démonstration à temps relatif."""
from pathlib import Path
import runpy
import unittest

demo = runpy.run_path(str(Path(__file__).with_name("validate-demo-studies.py")))
ORIGIN = {
    "start_utc": "2024-02-29T04:05:06Z",
    "source": "Requête transitoire v2 à temps relatif. Origine UTC fixée à la publication.",
}


class CalendarTest(unittest.TestCase):
    def setUp(self):
        self.original = {"run_id": "original", "accepted_steps": [{"pressure": 42.0}]}
        self.replay = dict(self.original, run_id="replay", calendar_origin=ORIGIN.copy())
        self.scenario = dict(ORIGIN, request={"duration_s": 3600})

    def check(self):
        return demo["check_replay_result"](self.original, self.replay, self.scenario, "cas")

    def test_origin_added_only_by_replay(self):
        self.check()
        self.assertNotIn("calendar_origin", self.original)

    def test_no_invented_origin(self):
        del self.replay["calendar_origin"]
        with self.assertRaises(ValueError):
            self.check()

    def test_corrupted_replay(self):
        for value in (None, {}, dict(ORIGIN, zone="UTC"), dict(ORIGIN, source="inconnu"),
                      dict(ORIGIN, start_utc="2024-02-29T04:05:07Z")):
            with self.subTest(value=value), self.assertRaises(ValueError):
                self.replay["calendar_origin"] = value
                self.check()

    def test_exact_utc_and_source_required_even_with_matching_replay(self):
        for value in ("2025-02-29T04:05:06Z", "2024-2-29T04:05:06Z", "2024-02-29T04:05:06+00:00",
                      "2024-02-29T04:05:06.0Z", "2024-02-29T24:00:00Z", None, 1):
            with self.subTest(value=value), self.assertRaises(ValueError):
                self.scenario["start_utc"] = self.replay["calendar_origin"]["start_utc"] = value
                self.check()
        self.scenario["start_utc"] = self.replay["calendar_origin"]["start_utc"] = ORIGIN["start_utc"]
        for source in ("autre", "", None):
            with self.subTest(source=source), self.assertRaises(ValueError):
                self.scenario["source"] = self.replay["calendar_origin"]["source"] = source
                self.check()

    def test_nested_or_unexpected_origin(self):
        self.scenario["request"]["calendar_origin"] = ORIGIN
        with self.assertRaises(ValueError):
            self.check()
        del self.scenario["request"]["calendar_origin"]
        self.original["calendar_origin"] = ORIGIN
        with self.assertRaises(ValueError):
            self.check()

    def test_calculation_still_compared(self):
        self.replay["accepted_steps"] = [{"pressure": 42.0001}]
        with self.assertRaisesRegex(ValueError, "accepted_steps"):
            self.check()


if __name__ == "__main__":
    unittest.main()
