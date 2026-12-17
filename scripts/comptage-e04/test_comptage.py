"""Recette R19, comparaison C04 et contrôle de l’extrait public ODRÉ."""

import copy
from decimal import Decimal
from hashlib import sha256
from pathlib import Path
import unittest

from comptage import CountingError, compare_c04, load, reconstruct
from odre import compare

HERE = Path(__file__).resolve().parent
CORPUS = HERE.parents[1] / "docs/testing/corpus/synthetic/odre"


class ReconstructionTest(unittest.TestCase):
    def setUp(self):
        self.archive = load((HERE / "r19.json").read_bytes())
        self.first, self.second = self.archive["intervals"]

    def test_exact_2200_kwh_with_propagated_bounds_and_substitution(self):
        report = reconstruct(self.archive)
        summary = report["summary"]
        self.assertEqual(summary["gross_energy_total_kwh"], {"value": "2200", "lower": "2158.2", "upper": "2242.2"})
        self.assertEqual(summary["known_volume_m3"], {"value": "200", "lower": "198", "upper": "202"})
        self.assertEqual(summary["weighted_pcs_on_covered_volume_kwh_m3"]["value"], "11")
        self.assertEqual(summary["energy_coverage_ms"], 7200000)
        self.assertEqual(report["intervals"][0]["method"], "gaz_sec_p_t_z")
        self.assertEqual(report["intervals"][1]["substituted_inputs"], ["reference_volume_m3"])
        self.assertEqual(report["intervals"][1]["observations"]["reference_volume_m3"]["quality"], "suspect")
        self.assertIn("reason", report["sources"]["substitution"])

    def test_missing_hour_is_not_zero_or_a_complete_total(self):
        self.archive["intervals"] = [self.second]
        report = reconstruct(self.archive)
        self.assertEqual(report["intervals"][0]["status"], "uncovered")
        self.assertIsNone(report["intervals"][0]["gross_energy_kwh"])
        self.assertEqual(report["summary"]["energy_coverage_ms"], 3600000)
        self.assertEqual(report["summary"]["known_energy_kwh"]["value"], "1100")
        self.assertIsNone(report["summary"]["gross_energy_total_kwh"])

    def test_volume_survives_bad_pcs_and_unknown_uncertainty_remains_unknown(self):
        bad = self.second["observations"]["pcs_kwh_m3"]
        bad.update(quality="bad", value=-42, absolute_bound=None)
        self.first["observations"]["compression_reference"]["absolute_bound"] = None
        report = reconstruct(self.archive)
        self.assertEqual(report["summary"]["volume_coverage_ms"], 7200000)
        self.assertEqual(report["summary"]["energy_coverage_ms"], 3600000)
        self.assertEqual(report["intervals"][1]["inputs_unavailable"], ["pcs_kwh_m3"])
        self.assertEqual(report["intervals"][1]["observations"]["pcs_kwh_m3"]["value"], -42)
        self.assertEqual(report["summary"]["known_energy_kwh"], {"value": "1100", "lower": None, "upper": None})

    def test_nonconstant_temperature_and_compressibility_keep_volume_weighted_pcs(self):
        values = self.first["observations"]
        values["volume_m3"]["value"] = 200
        values["temperature_k"]["value"] = Decimal("546.30")
        values["compression_meter"]["value"] = Decimal("0.8")
        values["compression_reference"]["value"] = Decimal("0.9")
        values["pcs_kwh_m3"]["value"] = 15
        self.second["observations"]["pcs_kwh_m3"]["value"] = 10
        report = reconstruct(self.archive)
        self.assertEqual(report["intervals"][0]["reference_volume_m3"]["value"], "225")
        self.assertEqual(report["summary"]["gross_energy_total_kwh"]["value"], "4375")
        self.assertEqual(Decimal(report["summary"]["weighted_pcs_on_covered_volume_kwh_m3"]["value"]),
                         Decimal(175) / Decimal(13))

    def test_retains_real_zero_as_measured_energy(self):
        for interval, field in ((self.first, "volume_m3"), (self.second, "reference_volume_m3")):
            interval["observations"][field].update(value=0, absolute_bound=0)
        summary = reconstruct(self.archive)["summary"]
        self.assertEqual(summary["gross_energy_total_kwh"], {"value": "0", "lower": "0", "upper": "0"})
        self.assertIsNone(summary["weighted_pcs_on_covered_volume_kwh_m3"])

    def test_rejects_bad_bases_and_invalid_correction_inputs(self):
        for field, value in (("combustion_temperature", "c25"), ("metering_temperature", "c15"),
                             ("metering_pressure_pa_abs", 100000), ("calorific", "net"), ("gas_basis", "wet")):
            with self.subTest(field=field):
                candidate = copy.deepcopy(self.archive)
                candidate["intervals"][0]["pcs_basis"][field] = value
                with self.assertRaises(CountingError):
                    reconstruct(candidate)
        self.second["volume_basis"]["metering_pressure_pa_abs"] = 100000
        with self.assertRaisesRegex(CountingError, "volume déjà corrigé"):
            reconstruct(self.archive)
        self.second["volume_basis"]["metering_pressure_pa_abs"] = 101325
        self.first["observations"]["temperature_k"].update(value=1, absolute_bound=1)
        with self.assertRaisesRegex(CountingError, "borne d’incertitude hors domaine"):
            reconstruct(self.archive)

    def test_rejects_duplicate_grid_intervals_and_unjustified_substitutions(self):
        self.archive["intervals"].append(self.first)
        with self.assertRaisesRegex(CountingError, "dupliqué"):
            reconstruct(self.archive)
        self.archive["intervals"].pop()
        del self.archive["sources"]["substitution"]["reason"]
        with self.assertRaisesRegex(CountingError, "provenance de série incomplète"):
            reconstruct(self.archive)

    def test_c04_matches_only_equal_bases_coverage_and_time(self):
        native = {"schema_version": "gazflow-comptage-c04-reference/v1", "start_utc_ms": 0,
                  "end_utc_ms": 7200000, "scope": self.archive["scope"], "gas_basis": "dry",
                  "source": "témoin de rapprochement synthétique",
                  "audit": {"duration_s": 7200,
                            "basis": {"metering_temperature": "c0", "combustion_temperature": "c0",
                                      "metering_pressure_pa_abs": 101325},
                            "deliveries": {self.archive["scope"]: {"reference_volume_m3": 200,
                                                                    "gross_energy_j": 7920000000}}}}
        report = reconstruct(self.archive)
        comparison = compare_c04(report, native)
        self.assertEqual(comparison["energy_delta_kwh"], "0")
        self.assertEqual(comparison["volume_delta_m3"], "0")
        native["audit"]["deliveries"][self.archive["scope"]]["reference_volume_m3"] = None
        self.assertIsNone(compare_c04(report, native)["volume_delta_m3"])
        native["audit"]["basis"]["combustion_temperature"] = "c25"
        native["end_utc_ms"] += 1000
        self.archive["intervals"].pop()
        self.assertEqual(compare_c04(reconstruct(self.archive), native)["reasons"],
                         ["different_interval", "different_basis", "incomplete_reconstruction"])

    def test_archived_c04_methane_result_against_prescribed_delivery(self):
        # Pure dry CH4, 10 kg/s withdrawn for 40 s, with C04 c25/c15 conventions.
        # These values are obtained from the prescribed flow and molar constants,
        # independently of the volume and gross energy reported by the solver.
        mass = Decimal(10) * 40
        moles = mass / Decimal("0.01604246")
        compression = 1 - Decimal("0.04452") ** 2
        molar_volume = compression * Decimal("8.3144621") * Decimal("288.15") / 101325
        volume = moles * molar_volume
        pcs = Decimal(890580) / molar_volume / 3600000

        basis = dict(self.archive["basis"], combustion_temperature="c25", metering_temperature="c15")
        meter_basis = {key: value for key, value in basis.items() if key not in ("combustion_temperature", "calorific")}
        conditions = {"kind": "synthetic", "method_version": "methane-pur/v1",
                      "reference": "Soutirage prescrit et constantes molaires CH₄ à c25/c15"}
        raw = dict(self.archive, scope="sink", basis=basis, sources={"methane": conditions},
                   grid={"start_utc_ms": 0, "end_utc_ms": 40000, "step_ms": 40000},
                   intervals=[{"start_utc_ms": 0, "end_utc_ms": 40000, "volume_basis": meter_basis, "pcs_basis": basis,
                               "observations": {name: {"source": "methane", "quality": "good", "value": value,
                                                       "absolute_bound": 0}
                                                for name, value in (("reference_volume_m3", volume), ("pcs_kwh_m3", pcs))}}])
        comparison = compare_c04(reconstruct(raw), load((HERE / "c04-reference.json").read_bytes()))
        self.assertEqual(comparison["status"], "compared")
        self.assertLess(abs(Decimal(comparison["energy_delta_kwh"])), Decimal("1e-8"))
        self.assertLess(abs(Decimal(comparison["volume_delta_m3"])), Decimal("1e-9"))


class OdreTest(unittest.TestCase):
    def setUp(self):
        self.data = (CORPUS / "profils.csv").read_bytes()
        self.manifest = load((CORPUS / "manifest.json").read_bytes())

    def test_published_day_gaps_are_preserved(self):
        result = compare(self.data, self.manifest)["profiles"]
        self.assertEqual({name: Decimal(item["delta_sum_minus_day_mwh"]) for name, item in result.items()},
                         {"hiver": Decimal(-11), "ete": Decimal(-13), "rampe": Decimal(0)})
        self.assertEqual(result["hiver"]["start_utc"], "2025-01-14T05:00:00+00:00")
        self.assertEqual(result["ete"]["start_utc"], "2025-08-16T04:00:00+00:00")

    def test_wrong_unit_and_truncation_are_refused(self):
        incompatible = copy.deepcopy(self.manifest)
        incompatible["unites"]["energie_journaliere"] = "MWh PCS (25 °C)"
        with self.assertRaisesRegex(CountingError, "bases incompatibles"):
            compare(self.data, incompatible)
        truncated = b"\n".join(self.data.splitlines()[:-1])
        with self.assertRaisesRegex(CountingError, "empreinte"):
            compare(truncated, self.manifest)
        self.manifest["fichiers_sha256"]["profils.csv"] = sha256(truncated).hexdigest()
        with self.assertRaisesRegex(CountingError, "24 heures"):
            compare(truncated, self.manifest)


if __name__ == "__main__":
    unittest.main()
