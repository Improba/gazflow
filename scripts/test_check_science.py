"""Refuser une dérive du tableau ou un lien vers une section disparue."""

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import check_science as science


class TestScience(unittest.TestCase):
    def test_scoped_replacement(self):
        before = "Avant\n<!-- chiffres:stock -->\n"
        after = "\n<!-- fin:stock -->\nAprès"
        self.assertEqual(
            science.update_block(before + "ancien" + after, "stock", "nouveau"),
            before + "nouveau" + after,
        )
        for text in (before, after, after + before, before + before + after):
            with self.assertRaises(ValueError):
                science.update_block(text, "stock", "nouveau")

    def test_read_only_rejects_stale_table(self):
        with (
            tempfile.TemporaryDirectory() as d,
            patch.object(science, "HYDROGEN", Path(d)),
        ):
            page = Path(d) / "README.md"
            original = "<!-- chiffres:pression -->\nvaleur périmée\n<!-- fin:pression -->\n<!-- chiffres:stock -->\n<!-- fin:stock -->"
            page.write_text(original)
            with (
                patch.object(science, "pressure_table", return_value="nouvelle valeur"),
                patch.object(science, "stock_table", return_value="stock"),
                patch.object(science, "ROOT", Path(d)),
            ):
                with self.assertRaisesRegex(ValueError, "Tableau différent"):
                    science.check_tables(False)
            self.assertEqual(page.read_text(), original)

    def test_blind_series_cannot_gain_an_untested_peak(self):
        report = science.read(science.VALIDATION / "series/eng2s-d02/resultats.json")
        report["models"]["dynamic"]["peak"] = {"count": 1}
        with patch.object(science, "read", return_value=report):
            with self.assertRaisesRegex(ValueError, "réserve EnG2S"):
                science.eng2s_table()

    def test_censored_passages_are_not_counted_as_pairs(self):
        report = science.read(science.NITROGEN / "trajet/delais.json")
        report["summary"][0]["counts"]["paired"] += 1
        with patch.object(science, "read", return_value=report):
            with self.assertRaisesRegex(ValueError, "passages observables"):
                science.delay_table()

    def test_mass_rejects_relabelled_failure(self):
        data = science.read(science.VALIDATION / "nominations/c12-day582/bilans.json")
        data[1]["accepted"] = True
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "Bilan du 582"):
                science.mass_table()

    def test_fuel_cannot_be_charged_twice(self):
        cost = science.read(science.VALIDATION / "nominations/c12-day582/cost.json")
        days = science.read(science.VALIDATION / "nominations/c12-day582/bilans.json")
        cost["hold"]["gas_purchase_eur"] += cost["hold"]["fuel_part_eur"]
        with patch.object(science, "read", side_effect=[cost, days]):
            with self.assertRaisesRegex(ValueError, "Valorisation incompatible"):
                science.energy_table()

    def test_scaling_rejects_repeated_pair(self):
        report = science.read(science.VALIDATION / "benchmarks/d14-full-networks/parallele.json")
        report["rows"][-1] = report["rows"][0]
        with patch.object(science, "read", return_value=report):
            with self.assertRaisesRegex(ValueError, "campagne parallèle"):
                science.scaling_table()

    def test_service_rejects_mislabelled_balance(self):
        data = science.read(science.VALIDATION / "transient/b14/maillage11.json")
        data["studies"]["outage"]["cases"][0]["residual_kg"] = 1.01e-7
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "Décision incohérente"):
                science.service_grid_table()

    def test_grid_refinement_requires_the_same_observation_times(self):
        data = science.read(science.VALIDATION / "transient/b14/maillage11.json")
        fine = data["studies"]["peak"]["fine_time_at_300s"]
        fine["maxima"]["pressure_pa"]["time_s"] = 150
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "hors grille"):
                science.service_grid_delta_table()

    def test_hydrogen_rejects_missing_outliers(self):
        data = science.read(science.VALIDATION / "h2-binary-thermophysics/detente-h2/resultats.json")
        data["overall"]["beyond_u"] = 0
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "Décompte"):
                science.hydrogen_jt_table()

    def test_bukacek_cannot_hide_a_missing_root(self):
        data = science.read(science.VALIDATION / "hydrates-e08/rosee/bukacek/resultats.json")
        data["fonseca"]["unbracketed"] = 0
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "Couverture de Bukacek"):
                science.bukacek_tables()

    def test_dew_cannot_mix_sample_sizes(self):
        data = science.read(science.VALIDATION / "hydrates-e08/rosee/bukacek/apparie.json")
        data["fonseca"]["heos"]["count"] = 6
        read = science.read
        with patch.object(science, "read", side_effect=lambda p: data if p.name == "apparie.json" else read(p)):
            with self.assertRaisesRegex(ValueError, "non apparié"):
                science.paired_dew_table()

    def test_local_references(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            page = root / "fiche.md"
            (root / "modèle.md").write_text("## État du gaz\n")
            page.write_text(
                "[Loi](mod%C3%A8le.md#état-du-gaz)\n```text\n[Ignoré](non.md)\n```\n"
            )
            self.assertEqual(science.check_links(root, [page]), 1)
            for link in ("modèle.md#supprimée", "absent.rs", "../"):
                page.write_text(f"[Source]({link})")
                with self.assertRaisesRegex(ValueError, "Liens locaux"):
                    science.check_links(root, [page])


if __name__ == "__main__":
    unittest.main()
