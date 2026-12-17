from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from prepare import digest, encoded, prepare, utc_text
from connecteurs import CONTEXT_SCHEMA, JOURNAL_SCHEMA, decision_freshness


class PrepareTests(unittest.TestCase):
    def setUp(self):
        self.directory = TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.d04, self.d07 = self.root / "d04", self.root / "d07"
        (self.d04 / "cycles").mkdir(parents=True)
        self.d07.mkdir()
        self.start = 107760000
        self.decision = self.start + 60000
        self.network = b'{"nodes":[],"edges":[]}'
        (self.d04 / "planning-network.json").write_bytes(self.network + b"\n")
        self.point = {"input_unit": "Pa(a)", "sensor": {"id": "x", "unit": "pa_abs"}, "max_age_ms": 60000}
        self.observations = encoded({"events": [], "sensors": [self.point["sensor"]]})
        self.mapping = encoded({"schema_version": "gazflow-d07-mapping/v1", "archive": {},
                                "points": {"x": self.point}})
        (self.d04 / "manifest.json").write_bytes(encoded({"observations_sha256": digest(self.observations)}))
        checkpoint = {"archive_sha256": "a" * 64}
        self.replay = {
            "schema_version": "gazflow-d07-replay/v1", "continuous_equals_resumed": True,
            "decision": {"utc_ms": self.decision, "latest": {"x": None}},
            "checkpoint": {**checkpoint, "utc_ms": self.decision},
        }
        self.report = {
            "schema_version": "gazflow-anticipation/v1", "issued_utc_ms": self.start,
            "processed_at_utc_ms": self.start, "valid_through_utc_ms": self.decision,
            "checkpoint": {**checkpoint, "utc_ms": self.start},
            "state_valid_at_processing": True, "pressure_freshness": "fresh", "confidence": "eligible",
            "estimate": {"utc_ms": self.start, "pressure_age_ms": 0},
            "planning_state": {
                "network_sha256": digest(self.network), "initial": {"method": "supplied"}, "model": {},
            },
        }

    def export(self, journal_changes=None):
        data = encoded(self.replay)
        identity = {"actor": "recette-reader", "role": "reader", "audit_id": 1, "grant_id": "b" * 64}
        context = encoded({"schema_version": CONTEXT_SCHEMA, "authorization": identity,
                           "mapping_sha256": digest(self.mapping)})
        (self.d07 / "observations.json").write_bytes(self.observations)
        (self.d07 / "replay.json").write_bytes(data)
        (self.d07 / "mapping.json").write_bytes(self.mapping)
        (self.d07 / "ingest-context.json").write_bytes(context)
        journal = {
            "schema_version": JOURNAL_SCHEMA, "state": "complete", "authorization": identity,
            "observations_sha256": digest(self.observations), "replay_sha256": digest(data),
            "ingest_context_sha256": digest(context),
            "decision_freshness": decision_freshness(self.replay["decision"], {"x": self.point}),
        }
        journal.update(journal_changes or {})
        journal["attestation"] = {"attestation_id": "c" * 64, "grant_id": identity["grant_id"], "audit_id": 2,
                                  "manifest_sha256": digest(encoded(journal))}
        (self.d07 / "journal.json").write_bytes(encoded(journal))
        (self.d04 / "cycles" / f"{self.start:016}.json").write_bytes(encoded(self.report))
        return prepare(self.d04, self.d07, self.start)

    def test_calendar_reconstruction_keeps_network_and_source_versions(self):
        plan = self.export()
        self.assertEqual(plan["time_utc"], utc_text(self.start))
        self.assertEqual(plan["estimation"]["decision_utc"], utc_text(self.decision))
        self.assertEqual(plan["network_sha256"], digest(self.network))
        self.assertEqual(plan["estimation"]["d04_cycle_sha256"], digest(encoded(self.report)))
        self.assertEqual(plan["estimation"]["d07_replay_sha256"], digest(encoded(self.replay)))

    def test_refuses_timeout_future_data_and_unrelated_measurement_archive(self):
        self.report["estimate"]["pressure_age_ms"] = 1
        with self.assertRaisesRegex(ValueError, "périmé"):
            self.export()
        self.report["estimate"]["pressure_age_ms"] = 0
        self.replay["decision"]["latest"] = {"x": {
            "measured_utc_ms": self.decision, "received_utc_ms": self.decision + 1, "quality": "good",
        }}
        with self.assertRaisesRegex(ValueError, "lecture future"):
            self.export()
        self.replay["decision"]["latest"] = {"x": None}
        self.observations += b" "
        with self.assertRaisesRegex(ValueError, "même rejeu"):
            self.export()

    def test_refuses_a_legacy_or_forged_ingest_proof(self):
        with self.assertRaisesRegex(ValueError, "rejeu D07 v3"):
            self.export({"schema_version": "gazflow-d07-journal/v1", "authorization": None})
        with self.assertRaisesRegex(ValueError, "fraîcheur du journal D07"):
            self.export({"decision_freshness": {"x": {"state": "fresh"}}})
        with self.assertRaisesRegex(ValueError, "contexte d’autorisation d’ingestion D07"):
            self.export({"authorization": {"actor": "replacement", "role": "reader", "audit_id": 2,
                                           "grant_id": "b" * 64}})


if __name__ == "__main__":
    unittest.main()
