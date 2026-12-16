"""Contrôles du comparateur C01 sans téléchargement, CoolProp ni solveur."""
from contextlib import redirect_stdout
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).resolve().parents[5] / "scripts/validate-h2-binary.py"
spec = importlib.util.spec_from_file_location("binary", SCRIPT)
binary = importlib.util.module_from_spec(spec)
spec.loader.exec_module(binary)


class BinaryTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.report = self.root / "report.json"
        point = {
            "id": "rho", "property": binary.DENSITY, "temperature_k": 300,
            "pressure_pa_abs": 1_000_000, "x_h2": 0.1, "observed": 5,
            "expanded_uncertainty": 0.1,
        }
        raw = binary.json_bytes(point) + b"\n"
        self.manifest = {
            "normalized_points_sha256": binary.checksum(raw), "alternative": {},
            "density": {"expected_points": 1}, "acoustics": {"expected_points": 0},
        }
        (self.root / "points.jsonl").write_bytes(raw)
        (self.root / "nist.out").write_text("1 4.5 0 0 0 400 0 0 0 0\n")
        (self.root / "rust.jsonl").write_text(json.dumps({"id": "rho", binary.DENSITY: 4.5}))
        self.ideal = {
            "model": "ideal_constant_cp", "inlet_pa_abs": 10e6, "outlet_pa_abs": 1e6,
            "temperature_k": 300.0, "x_h2": 0.1, "density_ratio": 0.1,
            "enthalpy_difference_j_kg": 0, "joule_thomson_k_pa": 0,
        }

    def compare(self):
        (self.root / "ideal-throttle.json").write_text(json.dumps(self.ideal))
        with patch.object(binary, "alternative_values", return_value=[5]), redirect_stdout(io.StringIO()):
            binary.compare(self.manifest, self.root, self.report)
        return json.loads(self.report.read_text())

    def test_equal_implementations_can_both_miss_measurement(self):
        report = self.compare()
        self.assertEqual(report["rust_nist_max_absolute_difference_si"][binary.DENSITY], 0)
        models = report["points"][0]["models"]
        self.assertEqual(models["gazflow_gerg2008"]["residual_relative_pct"], -10)
        self.assertTrue(models["nist_gerg2008"]["above_expanded_measurement_uncertainty"])
        self.assertFalse(models["coolprop_heos_beckmueller2021"]["above_expanded_measurement_uncertainty"])

    def test_changed_pressure_unit(self):
        path = self.root / "points.jsonl"
        path.write_text(path.read_text().replace("1000000", "1000"))
        with self.assertRaisesRegex(ValueError, "Empreinte"):
            self.compare()

    def test_wrong_gerg_result(self):
        (self.root / "nist.out").write_text("1 5 0 0 0 400 0 0 0 0\n")
        with self.assertRaisesRegex(ValueError, "désaccord"):
            self.compare()

    def test_throttle_requires_the_prescribed_state_and_absolute_tolerance(self):
        for key, value in (("x_h2", 0.5), ("temperature_k", 360.0), ("inlet_pa_abs", 10_000),
                           ("outlet_pa_abs", 1_000), ("density_ratio", 0.1 + 1e-12)):
            with self.subTest(key=key), patch.dict(self.ideal, {key: value}):
                with self.assertRaisesRegex(ValueError, "détente"):
                    self.compare()


if __name__ == "__main__":
    unittest.main()
