"""Contract tests use a copied file set, never edit the reference examples."""
import hashlib
import json
from pathlib import Path
import shutil
import tempfile
import unittest

from check import check, ContractError

HERE = Path(__file__).parent


class StudyTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "study"
        shutil.copytree(HERE / "nominal", self.root)

    def revise(self, name, mutate):
        path = self.root / name
        data = json.loads(path.read_bytes())
        mutate(data)
        path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
        if name != "manifest.json":
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            self.revise("manifest.json", lambda m: m["sha256"].update({name: digest}))

    def test_revision_unknown_or_full_sha(self):
        self.revise("engine.json", lambda e: e.update(revision=None))
        self.assertEqual(check(self.root)["status"], "converged")
        self.revise("engine.json", lambda e: e.update(revision="dev"))
        with self.assertRaises(ContractError):
            check(self.root)

    def test_interruption_before_first_publication(self):
        report = check(HERE / "interrupted")
        self.assertEqual(report["accepted_steps"], 1)
        self.assertEqual(report["published_steps"], 0)
        self.assertEqual(report["status"], "not_converged")

    def test_only_output_filter_keeps_calculation_identity(self):
        before = check(self.root)
        self.revise("publication.json", lambda p: p.update(output_mode="requested", times_s=[120]))
        after = check(self.root)
        self.assertEqual(before["calculation_sha256"], after["calculation_sha256"])
        self.assertNotEqual(before["publication_sha256"], after["publication_sha256"])
        self.assertEqual(after["published_steps"], 1)

    def test_changing_accepted_steps_or_forced_grid_changes_identity(self):
        a = check(self.root)
        self.revise("calendar.json", lambda c: c.update(accepted_times_s=[30, 60, 120]))
        self.revise("publication.json", lambda p: p.update(times_s=[30, 60, 120]))
        b = check(self.root)
        self.assertNotEqual(a["calculation_sha256"], b["calculation_sha256"])
        self.revise("calendar.json", lambda c: c.update(output_times_s=[30, 120]))
        self.assertNotEqual(b["calculation_sha256"], check(self.root)["calculation_sha256"])

    def test_model_and_engine_are_bound(self):
        a = check(self.root)
        self.revise("engine.json", lambda e: e.update(features=["nlp-ipopt"]))
        b = check(self.root)
        self.assertNotEqual(a["calculation_sha256"], b["calculation_sha256"])
        self.revise("scenario.json", lambda s: s["request"]["solver_options"].update(max_iterations=20))
        self.assertNotEqual(b["calculation_sha256"], check(self.root)["calculation_sha256"])

    def test_tampering(self):
        path = self.root / "network.json"
        path.write_bytes(path.read_bytes() + b" ")
        with self.assertRaisesRegex(ContractError, "network.json"):
            check(self.root)

    def test_unknown_version_and_ambiguous_units(self):
        self.revise("scenario.json", lambda s: s["units"].update(pressure="bar"))
        with self.assertRaisesRegex(ContractError, "pressure"):
            check(self.root)
        self.revise("manifest.json", lambda m: m.update(schema_version="gazflow-study/v9"))
        with self.assertRaisesRegex(ContractError, "schema_version"):
            check(self.root)

    def test_inconsistent_calendars(self):
        for times in ([], [120, 120], [100, 60], [0, 120], [60, 100], [60, 130]):
            with self.subTest(times=times):
                self.revise("calendar.json", lambda c: c.update(accepted_times_s=times))
                self.revise("publication.json", lambda p: p.update(times_s=times))
                with self.assertRaises(ContractError):
                    check(self.root)
        self.revise("calendar.json", lambda c: c.update(accepted_times_s=[60, 120], output_times_s=[90]))
        with self.assertRaises(ContractError):
            check(self.root)

    def test_no_hidden_or_invented_outputs(self):
        for times in ([60], [10, 120], [60, 60, 120]):
            self.revise("publication.json", lambda p: p.update(times_s=times))
            with self.assertRaises(ContractError):
                check(self.root)

    def test_invalid_or_local_input(self):
        for field in ("output_mode", "network_id", "delivery", "output_times_s"):
            self.revise("scenario.json", lambda s: s["request"].update({field: "local"}))
            with self.assertRaises(ContractError):
                check(self.root)
            shutil.copytree(HERE / "nominal", self.root, dirs_exist_ok=True)

    def test_reject_duplicate_keys_and_symlinks(self):
        path = self.root / "manifest.json"
        path.write_text('{"schema_version": "x", ' + path.read_text()[1:])
        with self.assertRaisesRegex(ContractError, "schema_version"):
            check(self.root)
        path.unlink()
        path.symlink_to((HERE / "nominal/manifest.json").resolve())
        with self.assertRaises(ContractError):
            check(self.root)

    def test_previous_export_is_read_only(self):
        result = json.loads((HERE.parent / "v2/steady-examples.json").read_bytes())["converged_response"]
        archive = self.root / "export.json"
        archive.write_text(json.dumps(dict(schema_version="gazflow-export/v2", network_id="example",
                                           kind="steady", result=result)))
        self.assertEqual(check(archive), {"schema_version": "gazflow-export/v2", "replayable": False})
        archive.write_text('{"schema_version":"gazflow-export/v2"}')
        with self.assertRaises(ContractError):
            check(archive)

    def test_no_step_and_no_result(self):
        self.revise("calendar.json", lambda c: c.update(accepted_times_s=[], status="ill_posed", reason="No anchor"))
        self.revise("publication.json", lambda p: p.update(times_s=[]))
        self.assertEqual(check(self.root)["status"], "ill_posed")

    def test_publication_can_fail_after_integration(self):
        before = check(self.root)
        self.revise("publication.json", lambda p: p.update(times_s=[60], status="failed", reason="Encoding"))
        after = check(self.root)
        self.assertEqual(after["status"], "converged")
        self.assertEqual(after["publication_status"], "failed")
        self.assertEqual(before["calculation_sha256"], after["calculation_sha256"])
        self.revise("publication.json", lambda p: p.update(times_s=[120]))
        with self.assertRaises(ContractError):
            check(self.root)

    def test_explicit_physical_inputs(self):
        for mutate in (
            lambda r: r["initial"]["conditions"]["pressure_pa_abs"].update(a=0),
            lambda r: r.update(initial=None),
            lambda r: r["closure"].pop("max_cell_length_m"),
            lambda r: r.update(duration_s="120"),
        ):
            shutil.copytree(HERE / "nominal", self.root, dirs_exist_ok=True)
            self.revise("scenario.json", lambda s: mutate(s["request"]))
            with self.assertRaises(ContractError):
                check(self.root)

    def test_grid_is_not_a_command(self):
        a = check(self.root)
        self.revise("calendar.json", lambda c: c.update(output_times_s=[]))
        self.revise("publication.json", lambda p: p.update(output_mode="requested", times_s=[120]))
        b = check(self.root)
        self.assertEqual(a["scenario_sha256"], b["scenario_sha256"])
        self.assertNotEqual(a["calculation_sha256"], b["calculation_sha256"])
        self.revise("scenario.json", lambda s: s["request"]["initial"]["conditions"]["pressure_pa_abs"].update(a=4e6))
        self.assertNotEqual(b["scenario_sha256"], check(self.root)["scenario_sha256"])
