"""Recette synthétique D07. Exige l'exécutable Rust lié au rejeu D01 original."""

import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

import connecteurs

from temoin_d07 import build_inputs, reference_packets

HERE = Path(__file__).resolve().parent
REPLAY = os.environ.get("D07_REPLAY_BINARY")
ACCESS_URL = os.environ.get("D07_ACCESS_URL")
TOKEN_DIRECTORY = os.environ.get("D07_TOKEN_DIRECTORY")


def load(path):
    return json.loads(path.read_bytes())


def save(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")


class SourceFiles(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.inputs = self.root / "entrees"
        build_inputs(self.inputs)
        self.config = self.inputs / "correspondance.json"


class SourceTest(SourceFiles):
    def test_equivalent_packets_leave_read_only_input_directory_unchanged(self):
        for path in self.inputs.iterdir():
            path.chmod(0o400)
        self.addCleanup(self.inputs.chmod, 0o700)
        self.inputs.chmod(0o500)
        before = {p.name: p.read_bytes() for p in self.inputs.iterdir()}
        expected = reference_packets()
        self.assertEqual(connecteurs.historian_packets(self.inputs / "historique.json"), expected)
        self.assertEqual(connecteurs.sqlite_packets(self.inputs / "mesures.sqlite"), expected)
        self.assertEqual(connecteurs.scada_packets(self.inputs / "telemetrie.jsonl", self.root,
                                                  40, 5000, []), expected)
        self.assertEqual({p.name: p.read_bytes() for p in self.inputs.iterdir()}, before)

    def test_sqlite_refuses_dangling_sidecar_and_wrong_schema(self):
        source = self.inputs / "mesures.sqlite"
        sidecar = source.with_name(source.name + "-journal")
        sidecar.symlink_to(self.inputs / "inexistant")
        with self.assertRaisesRegex(connecteurs.ConnectorError, "instantané SQLite requis"):
            connecteurs.sqlite_packets(source)

        wrong_schema = self.inputs / "mauvaises-colonnes.sqlite"
        with sqlite3.connect(wrong_schema) as db:
            db.execute("CREATE TABLE measurements(sequence INTEGER, payload TEXT)")
            db.execute("INSERT INTO measurements VALUES (1, '{}')")
        with self.assertRaisesRegex(connecteurs.ConnectorError, "colonnes SQLite attendues"):
            connecteurs.sqlite_packets(wrong_schema)

    def test_sqlite_rejects_snapshot_changed_during_read(self):
        source = self.inputs / "mesures.sqlite"
        stat = source.stat()
        original_parse = connecteurs.parse_json

        def modify_snapshot(data):
            os.utime(source, ns=(stat.st_atime_ns, stat.st_mtime_ns + 1_000_000_000))
            return original_parse(data)

        with mock.patch.object(connecteurs, "parse_json", side_effect=modify_snapshot):
            with self.assertRaisesRegex(connecteurs.ConnectorError, "modifié en cours de lecture"):
                connecteurs.sqlite_packets(source)

    def test_scada_resume_refuses_a_modified_suffix(self):
        path = self.inputs / "telemetrie.jsonl"
        events = []
        original_write = connecteurs.write_new

        def change_source(checkpoint, data):
            original_write(checkpoint, data)
            with path.open("ab") as source:
                source.write(b"{}\n")

        with mock.patch.object(connecteurs, "write_new", side_effect=change_source):
            with self.assertRaisesRegex(connecteurs.ConnectorError, "modifié lors de la reprise"):
                connecteurs.scada_packets(path, self.root, 40, 5000, events)
        self.assertEqual(events, [{"kind": "disconnected", "after_packets": 40}])


class AuthorizationTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.token = "A" * 43
        self.args = SimpleNamespace(access_url="http://127.0.0.1:8000", command="ingest",
                                    token_file=self.root / "reader.token", output=self.root / "run",
                                    collector=self.root / "collector")
        self.args.token_file.write_text(self.token + "\n", encoding="ascii")
        http = mock.patch.object(connecteurs, "HTTPConnection")
        self.connection = http.start().return_value
        self.addCleanup(http.stop)
        self.response = self.connection.getresponse.return_value
        self.response.status = 200
        self.response.headers.get_content_type.return_value = "application/json"
        self.response.getheader.return_value = "42"
        self.identity = {"actor": "example-reader", "role": "reader", "audit_id": 42, "grant_id": "a" * 64}
        self.response.read.return_value = connecteurs.encoded(self.identity)

    def test_uses_bearer_and_audited_response(self):
        self.assertEqual(connecteurs.authorize(self.args), self.identity)
        self.connection.request.assert_called_once_with(
            "POST", "/api/v2/connectors/ingest/authorization", body=b"",
            headers={"Authorization": "Bearer " + self.token},
        )
        receipt = {"attestation_id": "b" * 64, "grant_id": self.identity["grant_id"],
                   "audit_id": 43, "manifest_sha256": "c" * 64}
        self.response.getheader.return_value = "43"
        self.response.read.return_value = connecteurs.encoded(receipt)
        self.assertEqual(connecteurs.attest(self.args, self.identity, "c" * 64), receipt)
        self.connection.request.assert_called_with(
            "POST", "/api/v2/connectors/ingest/attestation",
            body=connecteurs.encoded({"grant_id": "a" * 64, "manifest_sha256": "c" * 64}),
            headers={"Authorization": "Bearer " + self.token, "Content-Type": "application/json"},
        )

    def test_denial_and_disconnection_leave_no_output(self):
        for status, message in ((401, "identification D06 refusée"),
                                (403, "non habilité"), (404, "indisponible"),
                                (503, "indisponible"), (307, "indisponible")):
            with self.subTest(status=status):
                self.response.status = status
                with self.assertRaisesRegex(connecteurs.ConnectorError, message):
                    connecteurs.ingest(self.args)
                self.assertFalse(self.args.output.exists())
        self.connection.getresponse.side_effect = ConnectionResetError()
        self.args.command = "publish"
        with self.assertRaisesRegex(connecteurs.ConnectorError, "inaccessible"):
            connecteurs.publish(self.args)
        self.assertFalse(self.args.collector.exists())
        self.assertEqual(self.connection.request.call_count, 6)

    def test_rejects_external_endpoint_or_invalid_audit(self):
        endpoint = self.args.access_url
        self.args.access_url = "http://example.test:8000"
        with self.assertRaisesRegex(connecteurs.ConnectorError, "adresse HTTP locale"):
            connecteurs.authorize(self.args)
        self.connection.request.assert_not_called()
        self.args.access_url = endpoint
        self.response.getheader.return_value = None
        with self.assertRaisesRegex(connecteurs.ConnectorError, "audit d’autorisation D06 invalide"):
            connecteurs.authorize(self.args)


@unittest.skipUnless(REPLAY and ACCESS_URL and TOKEN_DIRECTORY,
                     "D07_REPLAY_BINARY, D07_ACCESS_URL et D07_TOKEN_DIRECTORY requis")
class ConnectorTest(SourceFiles):
    def credentials(self, role):
        token = Path(TOKEN_DIRECTORY) / (role + ".token")
        if role == "intrus":
            token = self.root / "intrus.token"
            token.write_text("x" * 43, encoding="ascii")
        return "--access-url", ACCESS_URL, "--token-file", token

    def run_cli(self, *args, success=True):
        result = subprocess.run(
            [sys.executable, "-B", str(HERE / "connecteurs.py"), *map(str, args)],
            capture_output=True,
            text=True,
            check=False,
        )
        if success:
            self.assertEqual(result.returncode, 0, result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0)
        return result

    def ingest(self, transport, filename, out, *, extra=(), success=True, role="reader"):
        return self.run_cli(
            "ingest", "--transport", transport, "--input", self.inputs / filename,
            "--mapping", self.config, "--output", self.root / out, "--replay-bin", REPLAY,
            "--decision-ms", "160000", *self.credentials(role), *extra, success=success,
        )

    def assert_failure(self, transport, filename, name, message, **kwargs):
        result = self.ingest(transport, filename, name, success=False, **kwargs)
        journal = load(self.root / name / "journal.json")
        self.assertIn(message, result.stderr)
        self.assertEqual(journal["state"], "failed")
        self.assertIn(message, journal["error"])
        self.assertFalse((self.root / name / "observations.json").exists())
        self.assertFalse((self.root / name / "replay.json").exists())

    def test_identical_archive_and_d01_replay_with_outage(self):
        before = {p.name: hashlib.sha256(p.read_bytes()).digest() for p in self.inputs.iterdir()}
        self.ingest("historian", "historique.json", "fichier")
        self.ingest("sqlite", "mesures.sqlite", "base", role="validator")
        self.ingest(
            "scada-sim", "telemetrie.jsonl", "flux", role="admin",
            extra=("--disconnect-after", 40, "--outage-ms", 5000),
        )
        for filename in ("observations.json", "replay.json"):
            expected = (self.root / "fichier" / filename).read_bytes()
            for variant in ("base", "flux"):
                self.assertEqual((self.root / variant / filename).read_bytes(), expected)
        self.assertEqual(
            before, {p.name: hashlib.sha256(p.read_bytes()).digest() for p in self.inputs.iterdir()}
        )

        report = load(self.root / "flux" / "replay.json")
        self.assertEqual(report["schema_version"], "gazflow-d07-replay/v1")
        self.assertEqual(len(report["final"]["arrivals"]), 105)
        self.assertEqual(len({entry["event_id"] for entry in report["final"]["arrivals"]}), 100)
        self.assertEqual(sum(a["disposition"]["kind"] == "duplicate"
                             for a in report["final"]["arrivals"]), 5)
        self.assertEqual(sum(a["disposition"]["kind"] == "corrected"
                             for a in report["final"]["arrivals"]), 1)
        self.assertTrue(report["continuous_equals_resumed"])
        journal = load(self.root / "flux" / "journal.json")
        self.assertEqual(journal["state"], "complete")
        self.assertEqual(journal["authorization"]["role"], "admin")
        self.assertGreater(journal["authorization"]["audit_id"], 0)
        disconnect, resume = journal["transport_events"]
        self.assertEqual(disconnect, {"kind": "disconnected", "after_packets": 40})
        self.assertGreaterEqual(resume.pop("local_recovery_us"), 0)
        self.assertEqual(resume, {"kind": "resumed", "after_packets": 40, "simulated_outage_ms": 5000})
        self.assertEqual(load(self.root / "flux" / "transport-checkpoint.json")["next_sequence"], 41)

    def test_conversion_and_freshness_at_the_boundary(self):
        self.ingest("historian", "historique.json", "fichier", role="editor")
        report = load(self.root / "fichier" / "replay.json")
        latest = report["decision"]["latest"]
        self.assertEqual(latest["P_AMONT"]["unit"], "pa_abs")
        self.assertEqual(latest["P_AMONT"]["value"], 5_000_000.0)
        self.assertEqual(latest["P_AMONT"]["uncertainty_stddev"], 10_000.0)
        self.assertEqual(latest["P_AMONT"]["quality"], "good")
        self.assertEqual(latest["Q_AVAL"]["unit"], "kg_s")
        self.assertEqual(latest["Q_AVAL"]["value"], 2.0)
        self.assertEqual(latest["T_LOCALE"]["unit"], "kelvin")
        self.assertAlmostEqual(latest["T_LOCALE"]["value"], 293.15)
        self.assertEqual(latest["T_LOCALE"]["uncertainty_stddev"], 0.25)

        audit = load(self.root / "fichier" / "journal.json")
        self.assertEqual(audit["units"]["P_AMONT"],
                         {"input": "bar(a)", "d01": "bar_abs", "canonical": "pa_abs"})
        status = audit["decision_freshness"]
        self.assertEqual(status["P_AMONT"]["age_ms"], 60_000)
        self.assertEqual(status["P_AMONT"]["state"], "fresh")
        self.assertEqual(status["Q_AVAL"]["age_ms"], 61_000)
        self.assertEqual(status["Q_AVAL"]["state"], "stale")
        self.assertEqual(status["T_LOCALE"]["quality"], "suspect")
        self.assertEqual(status["T_LOCALE"]["state"], "fresh")
        self.assertEqual(status["P_ABSENTE"]["state"], "unavailable")
        self.assertEqual(status["P_ABSENTE"]["quality"], "missing")
        self.assertEqual(status["E_NON_RECUE"]["state"], "no_data")
        self.assertIsNone(latest["E_NON_RECUE"])

    def test_rejects_bad_reference_and_wrong_unit(self):
        packets = reference_packets()
        packets[0]["point"] = "SITE_INCONNU"
        save(self.inputs / "historique.json", packets)
        self.assert_failure("historian", "historique.json", "point-invalide", "point inconnu")
        packets[0] = reference_packets()[0]
        packets[0]["unit"] = "bar(g)"
        save(self.inputs / "historique.json", packets)
        self.assert_failure("historian", "historique.json", "unite-invalide", "unité attendue")
        mapping = load(self.config)
        mapping["points"]["AMONT/P"]["input_unit"] = "bar(g)"
        save(self.config, mapping)
        self.assert_failure("historian", "historique.json", "correspondance-invalide",
                            "référentiel d’unité incohérent")

    def test_d01_rejects_contradictory_values_and_absence_of_source_db(self):
        packets = reference_packets()
        conflict = dict(packets[0], value=123.0)
        save(self.inputs / "historique.json", packets + [conflict])
        self.assert_failure("historian", "historique.json", "contradiction", "contradictoire")
        self.assert_failure("sqlite", "absente.sqlite", "db-inconnue", "absente.sqlite")
        self.assertFalse((self.inputs / "absente.sqlite").exists())

    def test_rejects_invalid_clock_and_empty_or_malformed_packets(self):
        self.assert_failure(
            "historian", "historique.json", "date-hors-fenetre", "décision hors fenêtre",
            extra=("--decision-ms", 300000),
        )
        packets = reference_packets()
        save(self.inputs / "historique.json", [])
        self.assert_failure("historian", "historique.json", "vide", "aucun paquet")
        packets[0]["revision"] = True
        save(self.inputs / "historique.json", packets)
        self.assert_failure("historian", "historique.json", "revision-booleenne", "boolean")

    def test_sqlite_refuses_journal_and_view_and_preserves_input(self):
        journal = self.inputs / "mesures.sqlite-wal"
        journal.write_bytes(b"fixture")
        self.assert_failure("sqlite", "mesures.sqlite", "sqlite-journal", "instantané SQLite")
        journal.unlink()
        view_fixture = self.inputs / "vue.sqlite"
        with sqlite3.connect(view_fixture) as db:
            db.execute("CREATE VIEW measurements AS SELECT 1 AS sequence, '[]' AS payload")
        self.assert_failure("sqlite", "vue.sqlite", "sqlite-vue", "table ordinaire")

    def test_rejects_cuts_at_end_and_outside_scada(self):
        self.assert_failure(
            "scada-sim", "telemetrie.jsonl", "coupure-invalide", "coupure",
            extra=("--disconnect-after", 105, "--outage-ms", 5000),
        )
        self.assert_failure(
            "historian", "historique.json", "coupure-fichier", "scada-sim",
            extra=("--disconnect-after", 40),
        )

    def test_role_denial_and_collecting_is_separate_and_exclusive(self):
        refusal = self.ingest(
            "historian", "inexistant.json", "refus", role="intrus", success=False,
        )
        self.assertIn("identification D06 refusée", refusal.stderr)
        self.assertFalse((self.root / "refus").exists())
        self.ingest("historian", "historique.json", "fichier")
        result = self.root / "fichier"
        collector = self.root / "collecteur"
        for role, message in (("reader", "non habilité"), ("validator", "non habilité"),
                              ("intrus", "identification D06 refusée")):
            denied = self.run_cli(
                "publish", "--run", result, "--collector", collector, *self.credentials(role),
                success=False,
            )
            self.assertIn(message, denied.stderr)
            self.assertFalse(collector.exists())
        for role, target in (("editor", collector), ("admin", self.root / "collecteur-admin")):
            self.run_cli("publish", "--run", result, "--collector", target, *self.credentials(role))
            authorization = load(target / "results.json")["authorization"]
            self.assertEqual(authorization["role"], role)
            self.assertGreater(authorization["audit_id"], 0)
        publication = load(collector / "results.json")
        journal_path = result / "journal.json"
        journal_bytes = journal_path.read_bytes()
        journal = load(journal_path)
        self.assertEqual(publication["schema_version"], "gazflow-d07-collector/v3")
        self.assertEqual(publication["status"], "unapproved")
        self.assertEqual(publication["ingest_authorization"], journal["authorization"])
        self.assertEqual(publication["ingest_authorization"]["role"], "reader")
        self.assertEqual(publication["ingest_journal_sha256"], hashlib.sha256(journal_bytes).hexdigest())
        self.assertEqual(publication["ingest_attestation"], journal["attestation"])
        content = {key: value for key, value in publication.items() if key != "attestation"}
        self.assertEqual(publication["attestation"]["manifest_sha256"],
                         connecteurs.sha256(connecteurs.encoded(content)))
        self.assertEqual(publication["decision_freshness"]["Q_AVAL"]["state"], "stale")
        self.assertEqual(publication["replay_sha256"], hashlib.sha256(
            (result / "replay.json").read_bytes()
        ).hexdigest())
        self.run_cli("publish", "--run", result, "--collector", collector,
                     *self.credentials("editor"), success=False)
        self.assertEqual(load(collector / "results.json"), publication)

        old_journal = load(journal_path)
        old_journal["schema_version"] = "gazflow-d07-journal/v1"
        del old_journal["authorization"], old_journal["ingest_context_sha256"]
        old_journal["role"] = "reader"
        forged_freshness = load(journal_path)
        forged_freshness["decision_freshness"]["Q_AVAL"]["state"] = "fresh"
        substituted_identity = load(journal_path)
        substituted_identity["authorization"]["audit_id"] += 1
        for label, changed, message in (
            ("journal-v1", old_journal, "rejeu D07 v3"),
            ("fraicheur-alteree", forged_freshness, "fraîcheur du journal D07"),
            ("autorisation-alteree", substituted_identity, "contexte d’autorisation d’ingestion D07"),
        ):
            with self.subTest(label=label):
                save(journal_path, changed)
                target = self.root / label
                refusal = self.run_cli("publish", "--run", result, "--collector", target,
                                       *self.credentials("editor"), success=False)
                self.assertIn(message, refusal.stderr)
                self.assertFalse(target.exists())
        journal_path.write_bytes(journal_bytes)

        (result / "mapping.json").write_bytes(self.config.read_bytes() + b"\n")
        target = self.root / "correspondance-alteree"
        refusal = self.run_cli("publish", "--run", result, "--collector", target,
                               *self.credentials("editor"), success=False)
        self.assertIn("empreinte de la correspondance", refusal.stderr)
        self.assertFalse(target.exists())
        (result / "mapping.json").write_bytes(self.config.read_bytes())

        mapping_path, context_path = result / "mapping.json", result / "ingest-context.json"
        context_bytes = context_path.read_bytes()
        mapping = load(mapping_path)
        mapping["points"]["AVAL/Q"]["max_age_ms"] = 61000
        save(mapping_path, mapping)
        context = load(context_path)
        context["mapping_sha256"] = connecteurs.sha256(mapping_path.read_bytes())
        context_path.write_bytes(connecteurs.encoded(context))
        coordinated = load(journal_path)
        coordinated["ingest_context_sha256"] = connecteurs.sha256(context_path.read_bytes())
        points = {point["sensor"]["id"]: point for point in mapping["points"].values()}
        coordinated["decision_freshness"] = connecteurs.decision_freshness(
            load(result / "replay.json")["decision"], points,
        )
        manifest = {key: item for key, item in coordinated.items() if key != "attestation"}
        coordinated["attestation"]["manifest_sha256"] = connecteurs.sha256(connecteurs.encoded(manifest))
        save(journal_path, coordinated)
        target = self.root / "reecriture-coordonnee"
        refusal = self.run_cli("publish", "--run", result, "--collector", target,
                               *self.credentials("editor"), success=False)
        self.assertIn("preuve D06 différente de l’audit d’origine", refusal.stderr)
        self.assertFalse(target.exists())
        journal_path.write_bytes(journal_bytes)
        context_path.write_bytes(context_bytes)
        mapping_path.write_bytes(self.config.read_bytes())

        (result / "replay.json").write_text("{}", encoding="utf-8")
        corrupt = self.run_cli("publish", "--run", result, "--collector", self.root / "corrupt",
                               *self.credentials("editor"), success=False)
        self.assertIn("empreinte", corrupt.stderr)
        self.assertFalse((self.root / "corrupt").exists())

    @unittest.skipUnless(os.environ.get("D07_D01_OBSERVATIONS"), "archive D01 non fournie")
    def test_original_d01_recipe_produces_the_same_arrival_journal(self):
        reference_folder = Path(os.environ["D07_D01_OBSERVATIONS"])
        archive = load(reference_folder / "observations.json")
        metadata = {k: v for k, v in archive.items() if k not in ("sensors", "events")}
        points = {
            sensor["id"]: {"input_unit": sensor["unit"], "sensor": sensor, "max_age_ms": 60_000}
            for sensor in archive["sensors"]
        }
        packets = []
        for event in archive["events"]:
            raw = dict(event)
            raw["point"] = raw.pop("sensor")
            raw["unit"] = points[raw["point"]]["input_unit"]
            packets.append(raw)
        save(self.config, {"schema_version": "gazflow-d07-mapping/v1", "archive": metadata,
                           "points": points})
        save(self.inputs / "historique.json", packets)
        self.ingest(
            "historian", "historique.json", "original",
            extra=("--decision-ms", archive["window_start_utc_ms"] + 86_400_000),
        )
        result = self.root / "original"
        self.assertEqual(load(result / "observations.json"), archive)
        self.assertEqual(load(result / "replay.json")["final"]["arrivals"],
                         load(reference_folder / "arrivals.json"))


if __name__ == "__main__":
    unittest.main()
