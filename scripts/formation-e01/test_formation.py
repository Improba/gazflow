"""Critères R16 et recette intégrée avec le véritable moteur D01."""

import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

from formation import HERE, FormationError, ReplayD01, Session, check_scenario, encode, simulate

SCENARIO = json.loads((HERE / "scenario.json").read_bytes())
EXPECTED = json.loads((HERE / "attendus.json").read_bytes())
ACTIONS = (HERE / "actions-reference.jsonl").read_text(encoding="utf-8").splitlines()
REPLAY = os.environ.get("E01_REPLAY_BINARY")
GASLIB = os.environ.get("E01_GASLIB_NETWORK")


def visible_pressure(utc_ms):
    received = [event for event in SCENARIO["observations"]["events"] if event["received_utc_ms"] <= utc_ms]
    event = max(received, key=lambda item: (item["measured_utc_ms"], item["revision"]))
    return {"event_id": event["id"], "quality": event["quality"], "value": event["value"] * 100000,
            "received_utc_ms": event["received_utc_ms"]}


def check_witness(test, report):
    debrief = report["debriefing"]
    journal = report["journal"]
    start = SCENARIO["observations"]["window_start_utc_ms"]
    test.assertEqual([entry["sequence"] for entry in journal], list(range(1, len(ACTIONS) + 1)))
    test.assertEqual([entry["state"]["utc_ms"] - start for entry in journal], EXPECTED["elapsed_ms"])
    test.assertEqual([entry["state"]["paused"] for entry in journal], EXPECTED["paused"])
    test.assertEqual([entry["state"]["pressure"]["event_id"] for entry in journal],
                     EXPECTED["measurement_ids"])
    test.assertEqual([entry["sequence"] for entry in journal if entry["status"] == "refusé"],
                     EXPECTED["rejected_sequences"])
    decisions = []
    for action in ("acquitter", "limiter"):
        criterion = debrief["criteria"][action]
        decision = {key: value for key, value in criterion["decision"].items() if key != "utc_ms"}
        decisions.append({"action": action, "elapsed_ms": criterion["elapsed_ms"], **decision})
    test.assertEqual(decisions, EXPECTED["trainee_actions"])
    test.assertEqual(debrief["final_state"]["limit_kg_s"], EXPECTED["final_limit_kg_s"])
    test.assertEqual({key: debrief[key] for key in ("score", "maximum")}, EXPECTED["evaluation"])
    test.assertTrue(debrief["final_state"]["closed"])
    test.assertEqual(report["initial_state"]["pressure"]["value"], 4_850_000)
    test.assertTrue(journal[7]["state"]["alert"])
    test.assertFalse(journal[10]["state"]["alert"])


class FormationTest(unittest.TestCase):
    def setUp(self):
        self.session = Session(copy.deepcopy(SCENARIO), visible_pressure)

    def perform(self, actor, action, **data):
        return self.session.apply({"acteur": actor, "action": action, **data})

    def test_reference_schedule(self):
        report = simulate(self.session, ACTIONS)
        check_witness(self, report)
        self.assertEqual(encode(simulate(Session(SCENARIO, visible_pressure), ACTIONS)), encode(report))

    def test_roles_and_pauses_keep_the_state_unchanged(self):
        before = self.session.state()
        for actor, action in (("S01", "pause"), ("S01", "reprendre"), ("S01", "terminer"),
                              ("I01", "acquitter"), ("autre", "limiter")):
            result = self.perform(actor, action)
            self.assertEqual(result["reason"], "rôle non habilité")
            self.assertEqual(result["state"], before)
        start = self.session.start
        self.perform("I01", "avance", duree_ms=1)
        self.assertEqual((self.session.utc, self.session.remainder), (start + 2, 1))
        self.perform("I01", "pause")
        paused = self.session.state()
        self.assertEqual(self.perform("I01", "avance", duree_ms=40000)["state"], paused)
        self.assertEqual(self.perform("S01", "acquitter")["reason"], "séance en pause")
        self.perform("I01", "reprendre")
        self.perform("I01", "avance", duree_ms=1)
        self.assertEqual((self.session.utc, self.session.remainder), (start + 5, 0))

    def test_wrong_limit_and_incomplete_session_do_not_score_full(self):
        with self.assertRaisesRegex(FormationError, "clôture"):
            simulate(self.session, ACTIONS[:-1])
        wrong_limit = [line.replace('"limite_kg_s":18', '"limite_kg_s":19') for line in ACTIONS]
        report = simulate(Session(SCENARIO, visible_pressure), wrong_limit)
        self.assertEqual(report["debriefing"]["score"], 1)
        self.assertEqual(report["debriefing"]["final_state"]["limit_kg_s"], 19)
        self.session.apply(json.loads(ACTIONS[-1]))
        with self.assertRaisesRegex(FormationError, "après clôture"):
            self.perform("S01", "limiter", limite_kg_s=22)

    def test_real_network_fingerprint_is_required(self):
        with tempfile.TemporaryDirectory() as directory:
            impostor = Path(directory) / "GasLib-11.net"
            impostor.write_text("exit01", encoding="ascii")
            with self.assertRaisesRegex(FormationError, "empreinte du réseau"):
                check_scenario(SCENARIO, impostor)

    def test_bridge_uses_only_the_decision_prefix(self):
        utc = SCENARIO["observations"]["window_start_utc_ms"]
        future = visible_pressure(utc + 90000)
        payload = {"schema_version": "gazflow-d07-replay/v1", "continuous_equals_resumed": True,
                   "canonical_units": {"P_SORTIE": "pa_abs"},
                   "decision": {"utc_ms": utc, "latest": {"P_SORTIE": visible_pressure(utc)}},
                   "final": {"utc_ms": utc + 90000, "latest": {"P_SORTIE": future}}}
        bridge = ReplayD01(Path(sys.executable), SCENARIO["observations"], "P_SORTIE")
        response = subprocess.CompletedProcess([], 0, stdout=encode(payload))
        with mock.patch("formation.subprocess.run", return_value=response) as invoke:
            self.assertEqual(bridge(utc)["event_id"], "initiale")
        self.assertEqual(invoke.call_args.args[0], [str(bridge.binary), str(utc)])
        self.assertEqual(invoke.call_args.kwargs["input"], encode(SCENARIO["observations"]))
        payload["decision"]["latest"]["P_SORTIE"] = future
        response.stdout = encode(payload)
        with mock.patch("formation.subprocess.run", return_value=response):
            with self.assertRaisesRegex(FormationError, "postérieure à la décision"):
                bridge(utc)


@unittest.skipUnless(REPLAY and GASLIB, "E01_REPLAY_BINARY et E01_GASLIB_NETWORK requis")
class IntegrationTest(unittest.TestCase):
    def test_gaslib11_d01_session_reproducibility_and_replay(self):
        def run_cli(command, archive, *args, status=0):
            result = subprocess.run(
                [sys.executable, "-B", str(HERE / "formation.py"), command,
                 "--network", GASLIB, "--replay-bin", REPLAY, "--archive", str(archive), *map(str, args)],
                cwd=directory, capture_output=True, timeout=30, check=False,
            )
            self.assertEqual(result.returncode, status, result.stderr.decode())
            return result

        network = Path(GASLIB).read_bytes()
        with tempfile.TemporaryDirectory() as directory:
            first = Path(directory) / "first.json"
            second = Path(directory) / "second.json"
            run_cli("jouer", first, "--actions", HERE / "actions-reference.jsonl")
            run_cli("jouer", second, "--actions", HERE / "actions-reference.jsonl")
            self.assertEqual(first.read_bytes(), second.read_bytes())
            report = json.loads(first.read_bytes())
            check_witness(self, report)
            self.assertEqual(json.loads(run_cli("rejouer", first).stdout), report["debriefing"])
            run_cli("jouer", first, "--actions", HERE / "actions-reference.jsonl", status=2)
            self.assertEqual(first.read_bytes(), second.read_bytes())
            report["debriefing"]["score"] = 0
            second.write_bytes(encode(report))
            refusal = run_cli("rejouer", second, status=2)
            self.assertIn("archive différente", refusal.stderr.decode())
        self.assertEqual(Path(GASLIB).read_bytes(), network)


if __name__ == "__main__":
    unittest.main()
