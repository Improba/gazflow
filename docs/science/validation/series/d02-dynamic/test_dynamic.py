"""Small adversarial records only. No hydraulic evaluation or protected data."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import frozen
import prepare
import score


def pair(value):
    point = {"value": value, "nominal_95_half_width": .25}
    return point, point


class TestDynamic(unittest.TestCase):
    def test_source_pins(self):
        for path, digest in frozen.CASES.values():
            self.assertEqual(frozen.digest(frozen.HERE / path), digest)
        self.assertEqual(frozen.sources()[frozen.PROTOCOL_FILE], frozen.PROTOCOL)

    def test_coupled_result_uses_the_frozen_inputs(self):
        record = frozen.read(frozen.HERE / "coupled-result.json")
        sources = frozen.sources()
        sources.pop(frozen.PROTOCOL_FILE)
        sources["coupled.json"] = frozen.CASES["coupled"][1]
        # The archived result names the original validator, D01 and estimator.
        # Check their exact versions without assigning the new sources to the old run.
        archived = record["manifest"]["sources"].copy()
        self.assertEqual(archived.pop("frozen.py"),
                         "0b701dda01f307b41772871feb69d1ae60913c8c84bfc159fc96022531b2f325")
        self.assertEqual(archived.pop("measurement_replay.rs"),
                         frozen.spec()["estimator"]["d01_sha256"])
        self.assertEqual(sources.pop("frozen.py"),
                         "66a4e5ec005d41c1bc6fb6805a73ba5bb507d7eca540381928c73613d66d08e0")
        self.assertEqual(sources.pop("measurement_replay.rs"), frozen.D01_WITH_MASS)
        self.assertEqual(archived.pop("mesh.rs"),
                         frozen.spec()["estimator"]["mesh_sha256"])
        self.assertEqual(sources.pop("mesh.rs"), frozen.MESH_WITH_RECOVERY)
        self.assertEqual(archived, sources)

    def test_only_the_mass_unit_was_added(self):
        data = (frozen.STUDY / "src/measurement_replay.rs").read_bytes()
        original = frozen.spec()["estimator"]["d01_sha256"]
        with self.assertRaisesRegex(ValueError, "Source mismatch"):
            frozen.verify_replay(data + b" ", original)
        with self.assertRaisesRegex(ValueError, "Changed D01"):
            frozen.verify_replay(data, "0" * 64)

    def test_coupled_case_is_faster_and_keeps_the_same_gates(self):
        single, coupled = [frozen.read(frozen.HERE / path) for path, _ in frozen.CASES.values()]
        for field in ("estimator", "targets", "decision"):
            self.assertEqual(single[field], coupled[field])
        a, b = [prepare.dynamic_case(p, "test") for p in (single, coupled)]
        self.assertEqual(set(b["darcy"]), set(a["darcy"]) | {"bc"})
        self.assertEqual(b["darcy"].keys(), b["seed_flow_kg_s"].keys())
        self.assertEqual(b["profile_step_s"] * 2, a["profile_step_s"])
        for node in "BD":
            self.assertEqual(a["flow_kg_s"][node], b["flow_kg_s"][node][:49])

    def test_baseline_never_contains_the_current_sample(self):
        with patch.object(score, "COUNT", 4):
            self.assertEqual(score.baseline({0: 6, 2: 8, 3: 10}), {1: 6, 2: 6, 3: 8})

    def test_metrics_and_strict_tie(self):
        grid = [1, 2, 145, 146]
        truth = {i: [i * frozen.STEP_MS, 100, -5] for i in grid}
        values = {i: pair(-5) for i in grid}
        zero = score.grade(values, truth, 1, grid, values, frozen.spec())
        self.assertFalse(zero["passed"])
        self.assertEqual(zero["coverage"], 1.)
        previous = {i: pair(-4) for i in grid}
        values[146] = pair(-4.6)
        result = score.grade(values, truth, 1, grid, previous, frozen.spec())
        self.assertAlmostEqual(result["common_mae"], .1)
        self.assertEqual(result["coverage"], .75)
        self.assertEqual(result["before_bias"]["coverage"], 1.)
        self.assertEqual(result["after_bias"]["coverage"], .5)
        self.assertEqual(result["checks"], {"coverage": False, "maximum": True, "beats_hold": True})

    def test_commit_does_not_need_hidden_values_and_tampering_stops_early(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            (root / "measurements").mkdir()
            (root / "predictions").mkdir()
            data = root / "measurements/observations.json"
            predictions = root / "predictions/estimate.json"
            frozen.write(data, {})
            frozen.write(predictions, {"input_sha256": frozen.digest(data),
                                       "protocol_sha256": frozen.PROTOCOL, "elapsed_ns": 10})
            manifest = root / "manifest.json"
            frozen.write(manifest, {"sources": frozen.sources(), "data_sha256": frozen.digest(data)})
            score.commit(root, frozen.digest(manifest))
            key = frozen.digest(root / "commit.json")
            predictions.write_text("{}")
            with self.assertRaisesRegex(ValueError, "Unsealed predictions"):
                score.score(root, key)

    def test_reject_stationary_reference_or_failed_balance(self):
        rows = [{"time_s": i*300, "linepack_kg": 100., "max_mach_isothermal": .03,
                 "stock_defect_kg": 0., "pressure_pa_abs": {"A": 5e6},
                 "inlet_flow_kg_s": {"dc": -3.}, "outlet_flow_kg_s": {"dc": -3.}}
                for i in range(2)]
        with patch.object(prepare, "COUNT", 2):
            run = {"status": "converged", "readings": rows}
            with self.assertRaisesRegex(ValueError, "No resolved dynamic storage"):
                prepare.reference_check(run, frozen.spec()["reference"])
            rows[1]["stock_defect_kg"] = .1
            with self.assertRaisesRegex(ValueError, "Invalid reference"):
                prepare.reference_check(run, frozen.spec()["reference"])

    def test_refusal_status_and_stale_anchor(self):
        policy = frozen.spec()["estimator"]
        rows = [{"utc_ms": i*300000, "method": {"method": "snapshot"}, "out_of_service": [],
                 "state": None, "issues": ["pressure_stale"]} for i in range(2)]
        with patch.object(score, "COUNT", 2):
            with self.assertRaisesRegex(ValueError, "Wrong refusal reason"):
                score.check_frames(rows, "snapshot", policy)
            rows[0].update(state={}, pressure_age_ms=300000)
            with self.assertRaisesRegex(ValueError, "stale anchor"):
                score.check_frames(rows, "snapshot", policy)

    def test_duplicate_keys_are_never_last_writer_wins(self):
        with tempfile.TemporaryDirectory() as name:
            path = Path(name) / "input.json"
            path.write_text('{"value":100,"value":101}')
            with self.assertRaisesRegex(ValueError, "Duplicate"):
                frozen.read(path)
