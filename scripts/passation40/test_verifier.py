"""Small synthetic dossiers, independent of GasLib fixtures and pilot results."""
import csv
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

from alterer import changed_duration, read_archive
from verifier import check_answers, comparison, expected_answers, reference, replay_checks, VARIANTS

HERE = Path(__file__).resolve().parent
TEMPLATE = HERE.parents[1] / "docs/testing/passation40/reponses-vierges.csv"


def encoded(obj):
    return json.dumps(obj).encode()


def digest(raw):
    return sha256(raw).hexdigest()


def store(folder, raw, ext):
    name = digest(raw)
    (folder / (name + ext)).write_bytes(raw)
    return name


def fixture(folder):
    consignes, report, control = [folder / x for x in ("pack.b14", "report.json", "control.json")]
    consignes.write_bytes(b"synthetic F1 pack")
    pack = digest(consignes.read_bytes())
    network = digest(b"synthetic")
    clock = list(range(300, 86401, 300))
    campaign = {"schema_version": "gazflow-f1-report/v1", "file_sha256": pack,
                "studies": [], "log_sha256": {"browser": digest(b"browser")}}
    audit = {"studies": {}, "browser_sha256": campaign["log_sha256"]["browser"],
             "file_sha256": pack, "network_sha256": network, "status": "passed", "checked_steps": 864}
    for i, variant in enumerate(VARIANTS, 1):
        run, replay, cold = (f"transient-{key:032x}" for key in (i, i + 3, i + 6))
        data = {"scenario.json": {"start_utc": "2026-01-01T00:00:00Z", "source": "Témoin synthétique",
                                  "request": {"duration_s": 86400, "variant": variant}},
                "network.json": {}, "engine.json": {"revision": None},
                "calendar.json": {"accepted_times_s": clock, "output_times_s": clock, "status": "converged"},
                "publication.json": {"times_s": clock, "output_mode": "all_steps"}}
        manifest = {"schema_version": "gazflow-study/v1",
                    "sha256": {key: digest(encoded(value)) for key, value in data.items()}}
        stream = BytesIO()
        with ZipFile(stream, "w") as archive:
            for name, value in {**data, "manifest.json": manifest}.items():
                archive.writestr(name, encoded(value))
        key = store(folder, stream.getvalue(), ".zip")
        event = {"variant": variant, "network": "GasLib-40", "run": run, "zip_sha256": key}
        browser = dict(**event, replayId=replay, coldId=cold, terminal_matches=True, issues=[],
                       file_sha256=pack, network_sha256=network, steps=len(clock), status="converged", time_s=86400)
        campaign["studies"].append(dict(variant=variant, network="GasLib-40", browser=browser,
                                       reference_issues=[], differences=[]))
        boundary = digest(variant.encode())
        original = {"run_id": run, "status": "converged", "accepted_step_count": len(clock),
                    "last_accepted_time_s": clock[-1], "units": {"pressure": "Pa", "pressure_basis": "absolute"},
                    "summary": {"requested_end_s": 86400, "accepted": {"node_pressure_pa_abs": {
                        "coverage": {"complete": 288, "partial": 0, "missing": 0},
                    }}},
                    "model_stamp": {"network_sha256": network, "boundaries_sha256": boundary},
                    "accepted_steps": [{"time_s": t, "linepack_kg": t, "pressure_pa_abs": {"sink_12": t + i}}
                                       for t in clock]}
        export = encoded({"schema_version": "gazflow-export/v2", "kind": "transient",
                          "network_id": "GasLib-40", "result": original})
        audit["studies"][variant] = dict(**event, boundaries_sha256=boundary, export_sha256=store(folder, export, ".json"))
    report.write_bytes(encoded(campaign))
    audit["report_sha256"] = digest(report.read_bytes())
    control.write_bytes(encoded(audit))
    return consignes, report, control, folder


class PassationChecks(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.paths = fixture(Path(tmp.name))
        self.runs, self.network, self.pack, self.previous_ids, self.same_grid = reference(*self.paths, None)

    def test_answers_match_template_and_common_grid(self):
        expected = expected_answers(self.runs, self.network, self.pack)
        with TEMPLATE.open(newline="", encoding="utf-8") as file:
            template = {row["repere"] for row in csv.DictReader(file, delimiter=";")}
        self.assertEqual(template, expected.keys() | {f"{name}_rejeu" for name in VARIANTS.values()})
        self.assertTrue(self.same_grid)
        self.assertEqual(expected["nominal_pas"], 288)
        self.assertEqual(expected["comparaison_temps_s"], 300)

    def test_wrong_revision_rejected(self):
        with self.assertRaisesRegex(ValueError, "révision du moteur"):
            reference(*self.paths, "f" * 40)

    def test_no_positive_transcription_on_an_unconfirmed_control(self):
        path = self.paths[2]
        audit = json.loads(path.read_bytes())
        audit["status"] = "failed"
        path.write_bytes(encoded(audit))
        with self.assertRaisesRegex(ValueError, "incomplet ou refusé"):
            reference(*self.paths, None)

    def test_unrelated_campaign_rejected(self):
        self.paths[1].write_bytes(self.paths[1].read_bytes() + b"\n")
        with self.assertRaisesRegex(ValueError, "campagnes différentes"):
            reference(*self.paths, None)

    def test_modified_scenario_is_a_readable_zip_but_rejected(self):
        path = next(self.paths[3].glob("*.zip"))
        blob = path.read_bytes()
        original = read_archive(blob)
        changed = changed_duration(blob)
        with ZipFile(BytesIO(changed)) as zip_file:
            self.assertIsNone(zip_file.testzip())
            self.assertEqual(set(zip_file.namelist()), original.keys())
            for key, value in original.items():
                if key != "scenario.json":
                    self.assertEqual(value, zip_file.read(key))
            scenario = json.loads(original["scenario.json"])
            scenario["request"]["duration_s"] -= 1
            self.assertEqual(scenario, json.loads(zip_file.read("scenario.json")))
        with self.assertRaisesRegex(ValueError, "Empreinte de composant"):
            read_archive(changed)
        self.assertEqual(blob, path.read_bytes())

    def test_comparison_uses_only_common_times_and_earliest_tie(self):
        def run(rows):
            return {"accepted_steps": [{"time_s": t, "pressure_pa_abs": {"sink_12": v}} for t, v in rows]}

        self.assertEqual(comparison(run([(300, 10), (600, 12), (900, 20)]), run([(600, 14), (900, 18)])),
                         {"comparaison_points": 2, "comparaison_ecart_pa": 2, "comparaison_temps_s": 600})
        self.assertIsNone(comparison(run([(300, 10)]), run([(600, 14)]))["comparaison_ecart_pa"])

    def test_omission_duplicate_and_published_precision(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "reponses.csv"
            path.write_text("repere;valeur\nnominal_stock_kg;22 406 479,620\n", encoding="utf-8")
            targets = {"nominal_stock_kg": 22406479.619691804, "nominal_pas": 288}
            self.assertEqual(check_answers(path, targets), (["nominal_pas"], []))
            path.write_text("repere;valeur\nnominal_stock_kg;22 406 479,621\n", encoding="utf-8")
            self.assertEqual(check_answers(path, targets), (["nominal_pas"], ["nominal_stock_kg"]))
            path.write_text("repere;valeur\nnominal_pas;288\nnominal_pas;288\n", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "répété"):
                check_answers(path, targets)

    def test_objective_replay_match_and_old_identifier(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for index, (name, original) in enumerate(self.runs.items(), start=10):
                export = {
                    "schema_version": "gazflow-export/v2",
                    "kind": "transient",
                    "network_id": f"replay-network-{index:032x}",
                    "result": {**original, "run_id": f"transient-{index:032x}"},
                }
                (folder / f"{name}.json").write_text(json.dumps(export), encoding="utf-8")
            ids, mismatches = replay_checks(self.runs, self.previous_ids, folder)
            self.assertEqual(len(ids), 3)
            self.assertEqual(mismatches, [])
            path = folder / "nominal.json"
            altered = json.loads(path.read_bytes())
            altered["result"]["run_id"] = self.runs["nominal"]["run_id"]
            altered["result"]["accepted_steps"][-1]["linepack_kg"] += 1
            path.write_text(json.dumps(altered), encoding="utf-8")
            _, mismatches = replay_checks(self.runs, self.previous_ids, folder)
            self.assertIn("nominal : identifiant de rejeu réutilisé", mismatches)
            self.assertIn("nominal : accepted_steps diffère dans l’export du rejeu", mismatches)


if __name__ == "__main__":
    unittest.main()
