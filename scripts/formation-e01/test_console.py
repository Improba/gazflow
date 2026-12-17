"""Parcours à deux rôles de la console guidée, avec et sans le pont D01."""
from copy import deepcopy
from io import StringIO
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import formation
from test_formation import ACTIONS, GASLIB, HERE, REPLAY, SCENARIO, visible_pressure

# Même séquence que le fichier témoin. Les sélections de rôle restent hors journal.
WITNESS = (
    "1", "1", "12",  # I01 avance jusqu'à 30 s
    "0", "2", "1",  # S01 tente un acquittement prématuré
    "0", "1", "1", "2", "2", "1", "12", "3", "1", "2",
    "0", "2", "1",  # S01 acquitte à 40 s
    "0", "1", "1", "4",
    "0", "2", "2", "18",  # S01 choisit la limite à 50 s
    "0", "1", "1", "4", "1", "12", "4",
)


def inputs(commands):
    return StringIO("\n".join(commands) + "\n")


class GuideTest(unittest.TestCase):
    def setUp(self):
        self.session = formation.Session(deepcopy(SCENARIO), visible_pressure)
        self.screen = StringIO()

    def run_guide(self, *commands):
        return formation.guide(self.session, inputs(commands), self.screen)

    def test_refusals_pause_roles_and_replay_match_legacy_archive_exactly(self):
        report = self.run_guide(*WITNESS, "q", "unread")
        fixture = formation.simulate(formation.Session(deepcopy(SCENARIO), visible_pressure), ACTIONS)
        self.assertEqual(formation.encode(report), formation.encode(fixture))
        self.assertEqual(report["debriefing"]["score"], 2)
        journal = report["journal"]
        self.assertEqual(journal[4]["state"], journal[3]["state"])
        self.assertEqual([entry["command"]["acteur"] for entry in journal if entry["command"]["action"] == "acquitter"],
                         ["S01", "S01"])
        self.assertIn("Instructeur (I01)", self.screen.getvalue())
        self.assertIn("Stagiaire (S01)", self.screen.getvalue())
        self.assertIn("Aucune alerte visible à acquitter".lower(), self.screen.getvalue().lower())
        self.assertIn("Débriefing", self.screen.getvalue())
        self.assertIn("2 / 2", self.screen.getvalue())

    def test_state_is_causal_and_does_not_show_answers_or_preview(self):
        result = self.run_guide("1", "1", "12", "q")
        self.assertIsNone(result)
        screen = self.screen.getvalue()
        self.assertIn("30 s", screen)
        self.assertIn("48,5 bar abs", screen)
        self.assertNotIn("46,5", screen)
        self.assertNotIn("47,2", screen)
        self.assertNotIn("18 kg/s", screen)
        self.assertNotIn("35 s", screen)
        self.assertNotIn("90 s", screen)
        self.assertNotIn("Débriefing", screen)

    def test_unknown_roles_invalid_number_and_wrong_role_menu_do_not_issue_commands(self):
        scenario = deepcopy(SCENARIO)
        scenario["participants"] = {"formateur-A": "instructeur", "apprenant-B": "stagiaire"}
        self.session = formation.Session(scenario, visible_pressure)
        self.run_guide("admin", "2", "4", "2", "non numérique", "18,5", "0", "0", "1", "1", "1,002", "q")
        self.assertEqual([entry["command"] for entry in self.session.journal],
                         [{"acteur": "apprenant-B", "action": "limiter", "limite_kg_s": 0},
                          {"acteur": "formateur-A", "action": "avance", "duree_ms": 1002}])
        self.assertIn("acquittement préalable requis", self.screen.getvalue())
        self.assertIn("Choix invalide", self.screen.getvalue())
        self.assertIn("entier", self.screen.getvalue())
        self.assertNotIn("I01", self.screen.getvalue())
        self.assertNotIn("admin", self.screen.getvalue())

    def test_cannot_finish_early_or_while_paused_and_stops_reading_at_valid_end(self):
        source = inputs(("1", "4", "1", "100", "2", "4", "3", "4", "q"))
        report = formation.guide(self.session, source, self.screen)
        self.assertEqual(source.readline(), "q\n")
        journal = report["journal"]
        self.assertEqual([entry["reason"] for entry in journal if entry["status"] == "refusé"],
                         ["fin active de la fenêtre requise"] * 2)
        self.assertEqual(report["debriefing"]["score"], 0)
        self.assertIn("Fin de la fenêtre atteinte", self.screen.getvalue())
        self.assertIn("Aucune décision consignée", self.screen.getvalue())
        self.assertNotIn("18 kg/s", self.screen.getvalue())

    def test_out_of_range_limit_is_refused_without_losing_the_stagiaire_turn(self):
        self.run_guide("1", "1", "16", "0", "2", "1", "2", "-1", "2", "23", "2", "19", "q")
        first, second, third = self.session.journal[-3:]
        for item in (first, second):
            self.assertEqual(item["status"], "refusé")
            self.assertEqual(item["reason"], "limite entière hors plage de l’exercice")
            self.assertEqual(item["state"]["limit_kg_s"], 22)
        self.assertEqual(third["state"]["limit_kg_s"], 19)
        self.assertEqual(third["command"]["acteur"], "S01")

    def test_cli_cancel_and_eof_never_open_an_archive(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "seance.json"
            args = ["guider", "--network", "local.net", "--replay-bin", "replay_d07",
                    "--archive", str(archive)]
            for commands, status in [(("1", "1", "q"), 0), (("1", "1"), 2)]:
                with self.subTest(commands=commands):
                    session = formation.Session(deepcopy(SCENARIO), visible_pressure)
                    with patch("formation.prepare", return_value=session), patch("sys.stdin", inputs(commands)), \
                            patch("sys.stdout", StringIO()), patch("sys.stderr", StringIO()) as errors:
                        self.assertEqual(formation.main(args), status)
                    self.assertFalse(archive.exists())
                    if status:
                        self.assertIn("entrée interrompue", errors.getvalue())
            archive.write_text("archive précédente", encoding="utf-8")
            with patch("formation.prepare") as prepare, patch("sys.stderr", StringIO()):
                self.assertEqual(formation.main(args), 2)
                prepare.assert_not_called()
            self.assertEqual(archive.read_text(encoding="utf-8"), "archive précédente")

    def test_cli_exports_the_legacy_archive_and_it_replays(self):
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "seance.json"
            args = ["--network", "local.net", "--replay-bin", "replay_d07", "--archive", str(archive)]
            factory = lambda *unused: formation.Session(deepcopy(SCENARIO), visible_pressure)
            with patch("formation.prepare", side_effect=factory), patch("sys.stdin", inputs(WITNESS)), \
                    patch("sys.stdout", StringIO()) as screen:
                self.assertEqual(formation.main(["guider", *args]), 0)
            self.assertIn("Archive enregistrée", screen.getvalue())
            with patch("formation.prepare", side_effect=factory), patch("sys.stdout", StringIO()) as screen:
                self.assertEqual(formation.main(["rejouer", *args]), 0)
            self.assertEqual(json.loads(screen.getvalue()), json.loads(archive.read_bytes())["debriefing"])


@unittest.skipUnless(REPLAY and GASLIB, "E01_REPLAY_BINARY et E01_GASLIB_NETWORK requis")
class ConsoleIntegrationTest(unittest.TestCase):
    def test_real_bridge_guide_and_legacy_produce_the_same_archive(self):
        with tempfile.TemporaryDirectory() as directory:
            def cli(mode, path, *extra, in_text=None):
                outcome = subprocess.run(
                    [sys.executable, "-B", str(HERE / "formation.py"), mode, "--archive", str(path),
                     "--network", GASLIB, "--replay-bin", REPLAY, *map(str, extra)],
                    text=True, input=in_text, capture_output=True, timeout=30, check=False,
                )
                self.assertEqual(outcome.returncode, 0, outcome.stderr)
                return outcome.stdout

            guided = Path(directory) / "guide.json"
            legacy = Path(directory) / "legacy.json"
            screen = cli("guider", guided, in_text=inputs(WITNESS).getvalue())
            cli("jouer", legacy, "--actions", HERE / "actions-reference.jsonl")
            self.assertEqual(guided.read_bytes(), legacy.read_bytes())
            self.assertIn("2 / 2", screen)
            self.assertEqual(json.loads(cli("rejouer", guided))["score"], 2)
