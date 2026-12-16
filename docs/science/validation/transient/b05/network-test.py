"""Contrôles analytiques du code indépendant B05 et des métriques de comparaison."""

import math
from pathlib import Path
import runpy
import unittest

import numpy as np


DIRECTORY = Path(__file__).parent
REFERENCE = runpy.run_path(str(DIRECTORY / "network-reference.py"))
COMPARE = runpy.run_path(str(DIRECTORY / "network-compare.py"))


def single_pipe():
    return {
        "size": 0,
        "variant": "analytic",
        "contract": {"isothermal_sound_m_s": 340.0, "limits": {"max_mach_isothermal": 0.2}},
        "network": {
            "nodes": [{"id": "up"}, {"id": "down"}],
            "edges": [{"id": "line", "from": "up", "to": "down", "length_m": 10_000.0, "diameter_m": 0.5}],
        },
        "aliases": {"up": "up", "down": "down"},
        "source_pressure_pa_abs": {"up": 5e6, "down": 4.9e6},
        "pressure_pa_abs": {"up": 5e6},
        "flow_kg_s": {"down": [-16.0, -16.0]},
        "seed_flow_kg_s": {"line": 16.0},
        "darcy": {"line": 0.012},
        "profile_step_s": 60,
    }


class ReferenceTests(unittest.TestCase):
    def setUp(self):
        self.case = single_pipe()
        self.model = REFERENCE["Volumes"](self.case, {"max_cell_length_m": 2500.0})

    def test_fixed_pressure_and_mass_diagnostics_cannot_be_silently_discarded(self):
        self.case["contract"].update(duration_s=300, sample_interval_s=300)
        row = dict(pressure_pa_abs={"up": 5e6, "down": 4.9e6}, linepack_kg=10.,
                   inlet_flow_kg_s={"line": 16.}, outlet_flow_kg_s={"line": 16.},
                   cumulative_boundary_mass_kg=0., max_mach_isothermal=0.1)
        run = dict(size=0, variant="analytic", engine="scipy-radau", grid={}, status="converged",
                   readings=[dict(row, time_s=t) for t in (0, 300)])
        validate = COMPARE["validate_case_data"]
        self.assertEqual(len(validate(self.case, run, "scipy-radau", {}, False)), 2)
        run["readings"][-1]["pressure_pa_abs"]["up"] -= 1e5
        with self.assertRaisesRegex(ValueError, "Pression imposée"):
            validate(self.case, run, "scipy-radau", {}, False)
        run["readings"][-1]["pressure_pa_abs"]["up"] = 5e6
        run["readings"][-1]["cumulative_boundary_mass_kg"] = math.nan
        with self.assertRaisesRegex(ValueError, "non fini"):
            validate(self.case, run, "scipy-radau", {}, False)

    def test_exact_stationary_pressure_and_equilibrium(self):
        area = math.pi * 0.5**2 / 4
        expected = 5e6**2 - 0.012 * 340.0**2 * 10_000.0 * 16.0**2 / (0.5 * area**2)
        squares, flow = REFERENCE["steady_squared"](self.case)
        np.testing.assert_allclose(squares, [5e6**2, expected], rtol=2e-15)
        np.testing.assert_allclose(flow, [16.0], rtol=2e-15)
        np.testing.assert_allclose(self.model.rhs(0.0, self.model.initial), 0.0, atol=1e-12)

    def test_inventory_rate_and_jacobian_at_a_perturbed_state(self):
        model = self.model
        state = model.initial * np.linspace(0.98, 1.02, len(model.initial))
        derivative = model.rhs(0, state)
        inventory_rate = np.dot(derivative[:model.n_p], model.volume[model.free]) * 1e6 / model.c_sq
        self.assertAlmostEqual(inventory_rate, derivative[-1] * 1e6, places=10)
        direction = np.linspace(-0.4, 0.4, len(state))
        delta = 1e-5
        finite_difference = (model.rhs(0, state + delta * direction) - model.rhs(0, state - delta * direction)) / (2 * delta)
        np.testing.assert_allclose(model.jac(0, state) @ direction, finite_difference, rtol=1e-8, atol=1e-12)

    def test_direction_of_phase_lag_and_ratio_of_amplitude(self):
        points = np.arange(25)
        input_series = 100.0 * np.sin(2 * np.pi * points / 24)
        delayed = 1.03 * 100.0 * np.sin(2 * np.pi * (points - 1) / 24)
        result = COMPARE["compare_series"](input_series, delayed, 1.0, 1440, 60, True)
        self.assertAlmostEqual(result["positive_lag_s"], 60.0, places=12)
        self.assertAlmostEqual(result["amplitude_error_fraction"], 0.03, places=12)
        prefix = COMPARE["compare_series"](input_series[:8], delayed[:8], 1.0, 1440, 60, False)
        self.assertIsNone(prefix["positive_lag_s"])


if __name__ == "__main__":
    unittest.main()
