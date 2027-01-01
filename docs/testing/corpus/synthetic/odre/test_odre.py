"""Contrôles A02 et mutations en mémoire ou sur une copie du corpus."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import runpy
import shutil
import tempfile
import unittest
from unittest.mock import patch

CORPUS = Path(__file__).resolve().parent
VALIDATOR = CORPUS.parents[4] / "scripts/validate-odre.py"
SCRIPT = runpy.run_path(str(VALIDATOR))


class CorpusTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.corpus = Path(directory.name) / "odre"
        shutil.copytree(CORPUS, self.corpus, ignore=shutil.ignore_patterns("test_odre.py", "__pycache__"))
        self.load = SCRIPT["load_corpus"]
        substitution = patch.dict(self.load.__globals__, {"CORPUS": self.corpus})
        substitution.start()
        self.addCleanup(substitution.stop)

    def revise(self, name, old, new, *, update_hash=False):
        file = self.corpus / name
        raw = file.read_bytes()
        self.assertIn(old, raw)
        file.write_bytes(raw.replace(old, new, 1))
        if update_hash:
            manifest = self.corpus / "manifest.json"
            data = json.loads(manifest.read_bytes())
            data["fichiers_sha256"][name] = sha256(file.read_bytes()).hexdigest()
            manifest.write_text(json.dumps(data), encoding="utf-8")

    def test_reference_requests_pin_the_storage_law_and_verify_the_stamp(self):
        for case in SCRIPT["campaign_cases"]() + [SCRIPT["Case"]("constant", 60, 1000)]:
            request = SCRIPT["study_request"]("pipe", case, [(0, -6.)], case.dt, [])
            self.assertEqual(request["model_options"]["pipe_storage"], "isothermal")
            options = {"pipe_storage": "isothermal"}
            result = dict(status="converged", units=SCRIPT["API_UNITS"], output_mode="all_steps",
                          model_stamp={"model_options": options}, mesh={"max_cell_length_m": case.dx},
                          accepted_steps=[{"time_s": case.dt}], accepted_step_count=1,
                          last_accepted_time_s=case.dt)
            SCRIPT["check_run"](result, request)
            for replacement in ({}, {"pipe_storage": "thermal_relaxation"}):
                result["model_stamp"]["model_options"] = replacement
                with self.assertRaisesRegex(ValueError, "storage law"):
                    SCRIPT["check_run"](result, request)

    def test_corpus_and_plan(self):
        _, profiles, totals, regimes = self.load()
        self.assertEqual({name: len(row) for name, row in profiles.items()}, {"hiver": 24, "ete": 24, "rampe": 24})
        self.assertEqual([totals[tag]["ecart_mwh_pcs"] for tag in profiles], [-11, -13, 0])
        self.assertEqual([case["debit_kg_s"] for case in regimes], [0, 6, 12, 18])
        cases = SCRIPT["campaign_cases"]()
        self.assertEqual(len({case.name for case in cases}), 19)
        self.assertEqual(
            {(case.profile, case.integrator, case.interpolation) for case in cases if case.paired},
            {("hiver", "implicit_euler", "step"), ("ete", "implicit_euler", "step"),
             ("rampe", "implicit_euler", "step"), ("rampe", "tr_bdf2", "step"),
             ("rampe", "implicit_euler", "linear")},
        )
        self.assertEqual(sum(case.paired for case in cases), 5)

    def test_digest_rejects_an_edited_energy(self):
        self.revise("profils.csv", b",81228,", b",81229,")
        with self.assertRaisesRegex(ValueError, "SHA-256 altéré"):
            self.load()

    def test_normalization_rejects_an_edited_energy_with_new_digest(self):
        self.revise("profils.csv", b",81228,", b",81229,", update_hash=True)
        with self.assertRaisesRegex(ValueError, "facteur de normalisation altéré"):
            self.load()

    def test_manifest_rejects_wrong_energy_units(self):
        self.revise("manifest.json", b"MWh PCS", b"kWh PCS")
        with self.assertRaisesRegex(ValueError, "Unités ODRÉ"):
            self.load()

    def test_analytical_comparison_rejects_wrong_pressure_units(self):
        self.revise("attendus.json", b"Pa absolus", b"bar absolus", update_hash=True)
        with self.assertRaisesRegex(ValueError, "Unités des attentes analytiques"):
            self.load()

    def test_closed_form_rejects_altered_pressure_with_new_digest(self):
        self.revise("attendus.json", b"4984062.918063512", b"4984063.918063512", update_hash=True)
        with self.assertRaisesRegex(ValueError, "Pression analytique altérée"):
            self.load()


def response():
    hours = SCRIPT["HOURS"]
    # Le pic synthétique à 7 260 s se trouve entre les deux heures de sortie.
    steps = [
        {"time_s": time, "pressure_pa_abs": {"aval": 5_007_245 if time == 7260 else 4_999_999},
         "linepack_balance_error_kg": 0.0, "linepack_kg": 83_000}
        for time in sorted([*hours, 7260])
    ]
    full = {"accepted_steps": steps, "model_stamp": {"test": 1},
            "accepted_step_count": len(steps), "last_accepted_time_s": hours[-1]}
    full["summary"] = {
        "accepted_steps": len(steps), "last_accepted_time_s": hours[-1],
        "accepted": {"node_pressure_pa_abs": {
            "min": {"value": 4_999_999, "time_s": hours[0]},
            "max": {"value": 5_007_245, "time_s": 7260}}}}
    hourly = [step for step in steps if step["time_s"] in hours]
    slim = deepcopy(full)
    slim["accepted_steps"] = deepcopy(hourly)
    return full, slim, hourly


class ComparisonTests(unittest.TestCase):
    def test_peak_missing_from_hourly_series(self):
        full, slim, hourly = response()
        SCRIPT["match_pair"](full, slim, hourly)
        report = SCRIPT["report_steps"](full["accepted_steps"], hourly)
        self.assertEqual(report["maximum"]["temps_s"], 7260)
        self.assertEqual(SCRIPT["missed_peak"](report), 7246)
        with self.assertRaisesRegex(ValueError, "aucun maximum interhoraire"):
            SCRIPT["missed_peak"](SCRIPT["report_steps"](hourly, hourly))

    def test_pair_requires_complete_summary(self):
        full, slim, hourly = response()
        for result in (full, slim):
            result["summary"]["accepted"]["node_pressure_pa_abs"]["max"]["time_s"] = 7200
        with self.assertRaisesRegex(ValueError, "Extremum"):
            SCRIPT["match_pair"](full, slim, hourly)
        for result in (full, slim):
            del result["summary"]
        with self.assertRaisesRegex(ValueError, "absents"):
            SCRIPT["match_pair"](full, slim, hourly)

    def test_pair_rejects_changed_pressure(self):
        full, slim, hourly = response()
        slim["accepted_steps"][0]["pressure_pa_abs"]["aval"] += 1
        with self.assertRaisesRegex(ValueError, "états aux heures communes"):
            SCRIPT["match_pair"](full, slim, hourly)

    def test_response_rejects_wrong_pressure_basis(self):
        result = {"status": "converged", "units": {**SCRIPT["API_UNITS"], "pressure_basis": "gauge"}}
        with self.assertRaisesRegex(ValueError, "Unités de la réponse API"):
            SCRIPT["check_run"](result, {})


if __name__ == "__main__":
    unittest.main()
