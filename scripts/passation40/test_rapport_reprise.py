"""Contre-tests du dossier de reprise, sans navigateur ni calcul GazFlow."""

import json
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

from rapport_reprise import verify
from test_verifier import digest, encoded, fixture
from verifier import VARIANTS, reference, result


class RapportReprise(TestCase):
    def setUp(self):
        scratch = TemporaryDirectory(dir=Path(__file__).parent)
        self.addCleanup(scratch.cleanup)
        root = Path(scratch.name)
        self.consignes, self.campaign, self.control, self.archives = fixture(root)
        self.cold = root / "reprise"
        self.cold.mkdir()
        origins, network, pack, _, _ = reference(self.consignes, self.campaign, self.control, self.archives, None)
        source = json.loads(self.control.read_bytes())["studies"]
        self.proof = dict(schema_version="gazflow-passation40-cold/v1", initial_run_ids=[],
                          final_run_ids=[], network_sha256=network, profile_sha256=pack, studies={})
        report_sides = {}
        for index, (key, name) in enumerate(VARIANTS.items(), start=10):
            run = {**origins[name], "run_id": f"transient-{index:032x}",
                   "calendar_origin": {"start_utc": "2026-01-01T00:00:00Z", "source": "Témoin synthétique"}}
            source_zip = source[key]["zip_sha256"]
            (self.cold / f"{name}.zip").write_bytes((root / (source_zip + ".zip")).read_bytes())
            export = dict(schema_version="gazflow-export/v2", kind="transient",
                          network_id=f"replay-network-{index:032x}", result=run)
            (self.cold / f"{name}.json").write_bytes(encoded(export))
            self.proof["studies"][name] = dict(run_id=run["run_id"], source_zip_sha256=source_zip,
                                              replay_zip_sha256=source_zip, replay_export_sha256=digest(encoded(export)))
            self.proof["final_run_ids"].append(run["run_id"])
            self.proof["reopened_run_id"] = run["run_id"]
            report_sides[name] = {key: run[key] for key in ("run_id", "model_stamp", "calendar_origin", "status",
                                                            "last_accepted_time_s", "summary")}
            report_sides[name].update(network_sha256=network, requested_end_s=86400, published_step_count=288,
                                      nodal_pressure_coverage="Complète · 288/288", events=None,
                                      conditional_monitoring=None, initial_equilibrium=None)
        self.comparative = dict(reference=report_sides["nominal"], variant=report_sides["pointe"],
                                input_differences=None, pressure_comparison={"node_id": "sink_12",
                                    "common_instant_count": 288, "maximum_difference": {"time_s": 300,
                                        "reference_pa_abs": 301, "variant_pa_abs": 302,
                                        "variant_minus_reference_pa": 1, "absolute_difference_pa": 1}})
        self.write_comparative()

    def write_proof(self):
        (self.cold / "reprise.json").write_bytes(encoded(self.proof))

    def write_comparative(self):
        payload = encoded(self.comparative)
        self.proof["comparison_sha256"] = digest(payload)
        (self.cold / "comparatif.json").write_bytes(payload)
        self.write_proof()

    def audit(self):
        return verify(self.consignes, self.campaign, self.control, self.archives, self.cold, None)

    def test_cold_report_links_three_transfers_and_compares_two(self):
        summary = self.audit()
        self.assertEqual(len(summary["studies"]), 3)
        self.assertEqual(summary["pressure_comparison"], self.comparative["pressure_comparison"])
        raw = (self.cold / "nominal.json").read_bytes()
        self.assertEqual(result(raw, replay=True)["run_id"], summary["studies"]["nominal"]["replay"])
        with self.assertRaisesRegex(ValueError, "Export différent"):
            result(raw)

    def test_rejects_catalogue_that_was_not_empty(self):
        self.proof["initial_run_ids"] = [self.proof["final_run_ids"][0]]
        self.write_proof()
        with self.assertRaisesRegex(ValueError, "Catalogue initial"):
            self.audit()

    def test_rejects_a_report_that_only_exists_as_a_digest(self):
        (self.cold / "comparatif.json").unlink()
        with self.assertRaises(FileNotFoundError):
            self.audit()

    def test_rejects_resealed_report_with_wrong_signed_pressure(self):
        self.comparative["pressure_comparison"]["maximum_difference"]["variant_minus_reference_pa"] = -1
        self.write_comparative()
        with self.assertRaisesRegex(ValueError, "écart signé"):
            self.audit()

    def test_rejects_report_reusing_id_from_another_replay(self):
        self.comparative["reference"]["run_id"] = self.comparative["variant"]["run_id"]
        self.write_comparative()
        with self.assertRaisesRegex(ValueError, "Face du rapport"):
            self.audit()

    def test_rejects_third_replay_zip_from_the_other_variant(self):
        other = (self.cold / "pointe.zip").read_bytes()
        (self.cold / "indisponibilite.zip").write_bytes(other)
        self.proof["studies"]["indisponibilite"]["replay_zip_sha256"] = digest(other)
        self.write_proof()
        with self.assertRaisesRegex(ValueError, "demande.*différents"):
            self.audit()

    def test_rejects_resealed_replay_with_wrong_stock(self):
        path = self.cold / "indisponibilite.json"
        export = json.loads(path.read_bytes())
        export["result"]["accepted_steps"][-1]["linepack_kg"] = 0
        raw = encoded(export)
        path.write_bytes(raw)
        self.proof["studies"]["indisponibilite"]["replay_export_sha256"] = digest(raw)
        self.write_proof()
        with self.assertRaisesRegex(ValueError, "accepted_steps"):
            self.audit()
