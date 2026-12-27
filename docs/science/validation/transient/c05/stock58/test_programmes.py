"""Les programmes exportés reproduisent les consignes mesurées à 300 s."""
import json
from pathlib import Path
import tempfile
import unittest

from programmes import export
from reglage import original


class PublishedSchedules(unittest.TestCase):
    def test_only_final_pressure_changes_and_existing_edits_are_preserved(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            export(folder)
            export(folder)
            schedules = sorted(folder.glob("*-act.json"))
            self.assertEqual(len(schedules), 4)
            for path in schedules:
                code = path.name.split("-")[0]
                fixed = original(code)
                program = json.loads(path.read_bytes())
                self.assertGreater(program[-1]["delta_pa"], fixed[-1]["delta_pa"])
                program[-1]["delta_pa"] = fixed[-1]["delta_pa"]
                self.assertEqual(program, fixed)
            schedules[0].write_text("[]")
            with self.assertRaises(ValueError):
                export(folder)
            self.assertEqual(schedules[0].read_text(), "[]")
