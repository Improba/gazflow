"""E03 source and coverage checks. No external dependencies."""
import json
from pathlib import Path
import unittest

from sources import check_grid, read_hydrogen, read_carbon_dioxide

ROOT = Path(__file__).parent


class Controls(unittest.TestCase):
    def test_grid_is_complete(self):
        check_grid(json.loads((ROOT / "grid.json").read_text()))

    def test_wrong_unit_is_detected(self):
        grid = json.loads((ROOT / "grid.json").read_text())
        grid["points"][0]["p_pa"] /= 1000
        with self.assertRaises(ValueError):
            check_grid(grid)

    def test_incomplete_or_wrong_phase_is_detected(self):
        grid = json.loads((ROOT / "grid.json").read_text())
        grid["points"][0]["phase"] = "liquid"
        with self.assertRaises(ValueError):
            check_grid(grid)
        grid["points"].pop(0)
        with self.assertRaises(ValueError):
            check_grid(grid)

    def test_two_measurement_sources(self):
        h2 = read_hydrogen((ROOT / "h2.csv").read_text())
        co2 = read_carbon_dioxide((ROOT / "co2.csv").read_text())
        self.assertEqual(len(h2), 151)
        self.assertEqual(len(co2), 74)
        self.assertAlmostEqual(h2[0][1], 18802900)
        self.assertAlmostEqual(h2[0][3], 15.935 * 0.031 / 100)
        self.assertAlmostEqual(co2[0][1], 884920)
        self.assertAlmostEqual(co2[0][3], 0.049)


if __name__ == "__main__":
    unittest.main()
