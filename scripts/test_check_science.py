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
