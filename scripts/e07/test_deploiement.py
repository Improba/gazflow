"""Refus attendus du banc E07. Aucun serveur requis."""

from io import BytesIO
import json
import unittest
from zipfile import ZipFile

from deploiement import DEMO, compare_results, edited, later_schema, winner


class DeploymentChecks(unittest.TestCase):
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
