"""Refus attendus du banc E07. Aucun serveur requis."""

from io import BytesIO
import json
from pathlib import Path
import sqlite3
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock
from zipfile import ZipFile

import deploiement
from deploiement import (DEMO, compare_results, edited, later_schema, require_downgrade_refusal,
                         require_preserved, version, winner)


class DeploymentChecks(unittest.TestCase):
    def test_r22_checks_the_three_debug_binaries_before_launch(self):
        names = list(deploiement.R22_BINARIES)
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            (root / "back/dat").mkdir(parents=True)
            (root / "back/dat/GasLib-11.net").touch()
            binaries = [root / name for name in names]
            for path in binaries:
                path.write_bytes(path.name.encode())
            for index, key in enumerate([*names, None]):
                hashes = deploiement.R22_BINARIES.copy()
                if key:
                    hashes[key] = "0" * 64
                report = root / f"report-{index}.json"
                argv = ["deploiement.py", str(binaries[0]), str(binaries[1]), str(report),
                        "--sqlite-five", str(binaries[2]), "--r22"]
                with mock.patch.object(deploiement, "ROOT", root), mock.patch("sys.argv", argv), \
                     mock.patch.object(deploiement.os, "umask"), mock.patch.object(deploiement, "exercise") as run, \
                     mock.patch.object(deploiement, "checksum", side_effect=lambda path: hashes[path.name]):
                    if key:
                        with self.assertRaisesRegex(ValueError, key):
                            deploiement.main()
                        run.assert_not_called()
                    else:
                        deploiement.main()
                        run.assert_called_once()
                    data = json.loads(report.read_bytes())
                    self.assertEqual(data["schema"], "gazflow-deployment/v3")
                    self.assertIs(data["passed"], key is None)

    def test_r22_checks_original_values_and_only_two_proved_additions(self):
        before = {"run_id": "first", "summary": {"stock": 1.0}, "model_stamp": {
            "solver_options": {"relative_tolerance": 1e-8, "continuity_tolerance": 1e-12}}}
        origin = {"start_utc": "2026-02-01T10:20:30Z",
                  "source": "Requête transitoire v2 à temps relatif. Origine UTC fixée à la publication."}
        scenario = dict(origin, request={})
        check = {"is_equilibrium": True, "scaled_residual": 1e-8, "relative_mass_imbalance": 1e-12,
                 "max_relative_pressure_mismatch": 0., "max_relative_density_mismatch": 0.}
        result = dict(before, run_id="second", calendar_origin=origin, initial_equilibrium=check)
        expected = compare_results(before, dict(before, run_id="second"))
        self.assertEqual(deploiement.compare_five(before, result, scenario), expected)
        for change in ({"run_id": "first"}, {"new": 1}, {"summary": {"stock": 1}},
                       {"summary": {"stock": 1.00001}}, {"calendar_origin": dict(origin, source="other")}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                deploiement.compare_five(before, result | change, scenario)
        for change in ({"is_equilibrium": False}, {"is_equilibrium": 1}, {"scaled_residual": 1.1e-8},
                       {"relative_mass_imbalance": 1.1e-12}, {"max_relative_pressure_mismatch": -1e-20},
                       {"max_relative_density_mismatch": float("nan")}, {"other": 1}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                deploiement.compare_five(before, dict(result, initial_equilibrium=check | change), scenario)
        for missing in ("initial_equilibrium", "calendar_origin", "summary"):
            with self.assertRaises(ValueError):
                deploiement.compare_five(before, {k: v for k, v in result.items() if k != missing}, scenario)

    def test_r22_requires_both_replays_and_all_six_refusals_in_the_audit(self):
        events = []
        for index, status in enumerate([403, 400, 400] * 2 + [200, 200]):
            role = "reader" if status == 403 else "editor"
            events.append({"route": "/api/v2/studies/replay", "method": "POST", "id": index + 1,
                           "actor": "d07-" + role, "role": role, "http_status": status, "finished_at_utc": "ok"})
        self.assertEqual(deploiement.replay_audit(events[::-1]), [403, 400, 400] * 2 + [200, 200])
        for changed in (events[1:], events + events[:1], events[:-1] + [dict(events[-1], actor="d07-reader")],
                        events[:-1] + [dict(events[-1], finished_at_utc=None)]):
            with self.assertRaises(ValueError):
                deploiement.replay_audit(changed)

    def test_every_protected_migration_branch_has_its_own_access_file(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            first, second = [deploiement.protected_workspace(root, label) for label in ("source-v4", "sqlite3_to_5")]
            for folder in (first, second):
                raw = (folder / "access.json").read_bytes()
                entries = {p["role"]: p for p in json.loads(raw)["principals"] if p["id"] != "second-editor"}
                self.assertEqual(set(entries), {"editor", "admin", "validator", "reader"})
                for role, entry in entries.items():
                    key = (folder / "tokens" / f"{role}.token").read_bytes()
                    self.assertEqual(entry["token_sha256"], deploiement.sha256(key).hexdigest())
                    self.assertNotIn(key, raw)
            self.assertNotEqual((first / "access.json").read_bytes(), (second / "access.json").read_bytes())
            with self.assertRaises(FileExistsError):
                deploiement.protected_workspace(root, "source-v4")

    def test_only_local_id_can_change(self):
        old = {"run_id": "old", "accepted_steps": [{"a": 0.1}], "summary": {"a": 1}}
        new = dict(old, run_id="new")
        compare_results(old, new)
        for invalid in [old, dict(new, accepted_steps=[{"a": 0.100001}]),
                        dict(new, summary={}), dict(new, extra=True)]:
            with self.assertRaises(ValueError):
                compare_results(old, invalid)

    def test_edits_share_the_baseline_but_not_its_nodes(self):
        document = {"network_sha256": "a", "network": {"nodes": [{"elevation_m": 1.0}]}}
        a, b = edited(document, 1), edited(document, 2)
        self.assertEqual(document["network"]["nodes"][0]["elevation_m"], 1.0)
        self.assertEqual(a["base_sha256"], b["base_sha256"])
        self.assertNotEqual(a["network"], b["network"])

    def test_requires_exactly_one_conflict_and_a_persisted_winner(self):
        accepted = (200, {"network_sha256": "a"})
        rejected = (409, {"field": "base_sha256"})
        self.assertEqual(winner([rejected, accepted], accepted[1]), 1)
        for outcomes in [[accepted, accepted], [rejected, rejected], [accepted, (403, {})],
                         [accepted, (409, {"field": "other"})]]:
            with self.assertRaises(ValueError):
                winner(outcomes, accepted[1])
        with self.assertRaises(ValueError):
            winner([rejected, accepted], {"network_sha256": "old"})

    def test_future_version_changes_only_the_manifest(self):
        pieces = {key: b"{}" for key in DEMO["STUDY_MEMBERS"] if key != "manifest.json"}
        manifest = {"schema_version": "gazflow-study/v1",
                    "sha256": {key: DEMO["digest"](data) for key, data in pieces.items()}}
        stream = BytesIO()
        with ZipFile(stream, "w") as archive:
            for name, body in pieces.items():
                archive.writestr(name, body)
            archive.writestr("manifest.json", json.dumps(manifest))
        before = stream.getvalue()
        with ZipFile(BytesIO(later_schema(before))) as changed:
            self.assertEqual(json.loads(changed.read("manifest.json")),
                             manifest | {"schema_version": "gazflow-study/v99"})
            self.assertTrue(all(changed.read(name) == body for name, body in pieces.items()))
        self.assertEqual(json.loads(DEMO["archive_parts"](before)["manifest.json"]), manifest)

    def test_exact_refusal_required_from_both_older_binaries(self):
        for older, message in ((3, "version SQLite v2 inconnue : 5"),
                               (4, "historique de migrations SQLite inconnu ou incomplet, version 5")):
            with self.subTest(older=older):
                refusal = SimpleNamespace(returncode=1, stderr=message.encode())
                self.assertEqual(require_downgrade_refusal(refusal, older, 5), message)
                for other in (SimpleNamespace(returncode=0, stderr=message.encode()),
                              SimpleNamespace(returncode=1, stderr=b"GAZFLOW_PORT invalide")):
                    with self.assertRaisesRegex(ValueError, "refus explicite"):
                        require_downgrade_refusal(other, older, 5)

    def test_migration_must_preserve_existing_rows_and_their_multiplicity(self):
        source = {"v2_study_archives": ["zip"], "v2_access_audit": ["authorized", "authorized"],
                  "v2_run_approvals": ["approved"]}
        target = source | {"v2_access_audit": ["authorized", "authorized", "identity-refused"],
                           "v2_connector_attestations": ["sealed"]}
        require_preserved(source, target, allow_append=("v2_access_audit",))
        for altered in (target | {"v2_study_archives": ["other-zip"]},
                        target | {"v2_access_audit": ["authorized", "identity-refused"]},
                        {key: value for key, value in target.items() if key != "v2_run_approvals"}):
            with self.assertRaisesRegex(ValueError, "migration ou restauration"):
                require_preserved(source, altered, allow_append=("v2_access_audit",))
        with self.assertRaisesRegex(ValueError, "lignes altérées"):
            require_preserved(source, target)

    def test_sqlite_version_refuses_empty_or_gapped_migration_history(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "test.sqlite"
            connection = sqlite3.connect(path)
            self.addCleanup(connection.close)
            with connection:
                connection.execute("CREATE TABLE v2_store_migrations(version INTEGER PRIMARY KEY)")
            with self.assertRaisesRegex(ValueError, "historique"):
                version(path)
            with connection:
                connection.executemany("INSERT INTO v2_store_migrations VALUES (?)", [(1,), (2,), (3,), (5,)])
            with self.assertRaisesRegex(ValueError, "historique"):
                version(path)
            with connection:
                connection.execute("INSERT INTO v2_store_migrations VALUES (4)")
            self.assertEqual(version(path), 5)

    def test_cli_retains_the_original_two_binary_recipe(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "back/dat").mkdir(parents=True)
            (root / "back/dat/GasLib-11.net").touch()
            binaries = [root / f"binary-{item}" for item in (3, 4, 5)]
            for path in binaries:
                path.write_bytes(path.name.encode())
            for flags, schema, latest in (([], "gazflow-deployment/v1", None),
                                         (["--sqlite-five", str(binaries[2])], "gazflow-deployment/v2", binaries[2])):
                report = root / (schema.rsplit("/", 1)[-1] + ".json")
                argv = ["deploiement.py", str(binaries[0]), str(binaries[1]), str(report), *flags]
                with mock.patch.object(deploiement, "ROOT", root), mock.patch("sys.argv", argv), \
                     mock.patch.object(deploiement.os, "umask"), mock.patch.object(deploiement, "exercise") as run:
                    deploiement.main()
                run.assert_called_once()
                self.assertEqual(run.call_args.args[-1], latest)
                output = json.loads(report.read_bytes())
                self.assertTrue(output["passed"])
                self.assertEqual(output["schema"], schema)
