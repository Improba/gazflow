"""Contrôle du calendrier et des extrema après un aller-retour CSV."""

import csv
import json
from math import isfinite
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from exporter import exporter
from etude46 import arrondir, cycles, fonds


class Export(unittest.TestCase):
    def test_relecture(self):
        archive = json.loads(Path(__file__).with_name("resultats.json").read_text())
        with TemporaryDirectory() as tmp:
            sortie = Path(tmp) / "series"
            exporter(sortie)
            self.assertEqual(sorted(p.name for p in sortie.iterdir()),
                             ["ondes46-I.csv", "ondes46-II.csv"])
            for m, montage in enumerate(("I", "II"), 1):
                with (sortie / f"ondes46-{montage}.csv").open(encoding="utf-8", newline="") as f:
                    lecteur = csv.DictReader(f)
                    self.assertEqual(lecteur.fieldnames, [
                        "montage", "temps_s", "dp2_visqueux_pa", "dp3_visqueux_pa",
                        "dp2_complet_pa", "dp3_complet_pa", "dp2_rampe_pa", "dp3_rampe_pa"])
                    lignes = list(lecteur)
                self.assertEqual(len(lignes), 6270)
                self.assertEqual(lignes[0]["temps_s"], "0.00000000000")
                self.assertEqual(lignes[-1]["temps_s"], "0.02448828125")
                for i, ligne in enumerate(lignes):
                    self.assertNotIn(None, ligne)
                    self.assertEqual(ligne["montage"], montage)
                    self.assertAlmostEqual(float(ligne["temps_s"]), i * 3.90625e-6, places=14)
                pas_ms = float(lignes[1]["temps_s"]) * 1000
                for loi, voies in archive["voies"].items():
                    for v in voies:
                        if v["m"] != m:
                            continue
                        champ = f"dp{v['fond']}_{loi}_pa"
                        p = [float(ligne[champ]) for ligne in lignes]
                        self.assertTrue(all(map(isfinite, p)))
                        t = fonds.mode(m, v["fond"])[0]
                        for debut, ref in ((3 - m, v["grilles"][2]), (2 - m, v["avance"])):
                            mesures = arrondir(cycles(p, pas_ms, t, debut))
                            self.assertEqual(mesures, {k: ref[k] for k in mesures})

    def test_dossier_existant(self):
        with TemporaryDirectory() as tmp:
            with self.assertRaises(FileExistsError):
                exporter(Path(tmp))
            self.assertFalse(list(Path(tmp).iterdir()))

    def test_refus_serie_invalide(self):
        with TemporaryDirectory() as tmp:
            sortie = Path(tmp) / "series"
            for courbe in ([0] * 6269, [0] * 6271, [0] * 6269 + [float("nan")]):
                with patch("exporter.reponses", return_value={(1, 2): courbe}):
                    with self.assertRaises(ValueError):
                        exporter(sortie)
                self.assertFalse(sortie.exists())


if __name__ == "__main__":
    unittest.main()
