"""Check the frozen Rust trace and reject target leakage or malformed trajectories."""
from copy import deepcopy
import unittest

from passage import HERE, prepare, read, score


class Passage(unittest.TestCase):
    def setUp(self):
        self.data = read(HERE / "inputs.json")
        self.reading = read(HERE / "readings.json")
        self.trace = read(HERE / "report.json")

    def test_constants_and_signed_discrepancies(self):
        result = score(self.data, self.trace, self.reading)
        self.assertAlmostEqual(result["reading_sensitivity_s"], 250 / 1122)
        ref, air = result["runs"]["reference"], result["runs"]["upstream"]
        self.assertAlmostEqual(ref["speed_m_s"], 3.49230521)
        self.assertAlmostEqual(air["speed_m_s"], 2.91506468)
        self.assertAlmostEqual(air["downstream"]["observed_elapsed_s_approx"], 606 * 25 / 1122)
        self.assertAlmostEqual(air["outlet"]["observed_elapsed_s_approx"], 888 * 25 / 1122)
        for point in ("downstream", "outlet"):
            self.assertLess(ref[point]["time_error_s"], -result["reading_sensitivity_s"])
            self.assertGreater(air[point]["time_error_s"], result["reading_sensitivity_s"])
        self.assertGreater(ref["downstream"]["position_error_m"], 5)
        self.assertLess(air["downstream"]["position_error_m"], -2)

    def test_reading_does_not_change_prediction(self):
        before = score(self.data, self.trace, self.reading)
        self.reading["outlet_x_px"] += 12
        after = score(self.data, self.trace, self.reading)
        for key in before["runs"]:
            a = before["runs"][key]["outlet"]
            b = after["runs"][key]["outlet"]
            self.assertEqual(a["predicted_elapsed_s"], b["predicted_elapsed_s"])
            self.assertNotEqual(a["time_error_s"], b["time_error_s"])

    def test_reject_contamination_and_changed_inputs(self):
        for changed in ({"arrival_s": 20}, {"speed_m_s": 3}, {"bypass_fraction": 0.01},
                        {"mass_inlet_kg_s": 0}, {"downstream_m": 62}):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                prepare({**self.data, **changed})
        with self.assertRaises(ValueError):
            score({**self.data, "mass_inlet_kg_s": 0.01}, self.trace, self.reading)

    def test_reject_incomplete_or_modified_trace_and_clock(self):
        for field in ("runs", "positions", "time_s", "node"):
            changed = deepcopy(self.trace)
            positions = changed["runs"][0]["track"]["positions"]
            if field == "runs":
                changed["runs"].pop()
            elif field == "positions":
                positions.pop()
            else:
                positions[1][field] = 123
            with self.subTest(field=field), self.assertRaises(ValueError):
                score(self.data, changed, self.reading)
        with self.assertRaises(ValueError):
            score(self.data, self.trace, {**self.reading, "outlet_x_px": 600})
