import contextlib
from copy import deepcopy
from io import StringIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from auditer import MINUTE, SCHEMA, availability, campaign, main, read_shift, score


START = 86_400_000
BALANCE = {"half_width_kg_s": 0.1, "residual_kg_s": -0.02}


def receipt(index, sections, delay=7_000):
    issued = START + index * MINUTE
    return {
        "issued_utc_ms": issued,
        "received_utc_ms": issued + delay,
        "record_sha256": f"{index:064x}",
        "assessment": {
            "utc_ms": issued,
            "unobservable_sections": sections,
            "balances": {
                section: dict(BALANCE) for section in ("up", "down") if section not in sections
            },
            "alarms": [],
        },
        "verdict": "abstain",
    }


def report():
    return {
        "schema": SCHEMA,
        "committed_actions": 12,
        "restored_actions": 3,
        "cycles": 6,
        "pending_acknowledgements": 2,
        "schedule_complete": False,
        "head_sha256": "a" * 64,
        "input_sha256": "b" * 64,
        "receipts": [
            receipt(0, ["up", "down"]),
            receipt(1, ["up"], MINUTE),
            receipt(2, ["up"], MINUTE + 1),
            receipt(3, ["down"]),
            receipt(4, ["up"]),
        ],
    }


class AuditTest(unittest.TestCase):
    def setUp(self):
        self.temporary = TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.path = Path(self.temporary.name) / "report.result.json"

    def load(self, result, first=None):
        self.path.write_text(json.dumps(result), encoding="utf-8")
        return read_shift(self.path, first)

    def test_windows_startup_fifo_and_delay_boundary(self):
        data = availability(self.load(report()))
        self.assertEqual(data["amorcage"]["troncons_non_observables"], ["up", "down"])
        self.assertEqual(data["cycles_recus_apres_60s"], 1)
        self.assertEqual(data["cycles_sans_recu"], 1)
        self.assertEqual(data["acquittements_en_attente"], 2)
        self.assertEqual(data["fenetre_sans_recu"]["premiere_cloture_utc"],
                         "1970-01-02T00:05:00.000Z")
        window, last = data["troncons"]["up"]["fenetres_non_observables_hors_amorcage"]
        self.assertEqual(window["premiere_cloture_utc"], "1970-01-02T00:01:00.000Z")
        self.assertEqual(window["fin_exclue_utc"], "1970-01-02T00:03:00.000Z")
        self.assertEqual(window["premier_recu_utc"], "1970-01-02T00:02:00.000Z")
        self.assertEqual(window["retard_max_ms"], 60_001)
        self.assertEqual(last["minutes"], 1)
        self.assertEqual(data["troncons"]["down"]["minutes_non_observables_hors_amorcage"], 1)

    def test_verdict_and_alarm_independence(self):
        original = report()
        expected = availability(self.load(original))
        modified = deepcopy(original)
        for row in modified["receipts"]:
            row["verdict"] = "alarm"
            row["assessment"]["alarms"] = [{"kind": "simulated_loss"}]
        self.assertEqual(availability(self.load(modified)), expected)

    def test_score_keeps_episode_overlap_and_first_reception_clocks(self):
        outcome = score(self.load(report()), ((1, 2, "up"), (3, 3, "up")))
        first, second = outcome["episodes"]
        self.assertTrue(first["perte_manquee"])
        self.assertEqual(first["minutes_non_observables"], 2)
        self.assertEqual(first["premier_signal"]["delai_depuis_premiere_cloture_ms"], 60_000)
        self.assertEqual(first["premier_signal"]["delai_depuis_debut_ms"], 120_000)
        self.assertTrue(first["premier_signal"]["recu_avant_ou_a_la_fin_physique"])
        self.assertIsNone(second["premier_signal"])
        self.assertEqual(outcome["minutes_sans_perte_hors_amorcage"], 1)
        self.assertEqual(len(outcome["minutes_sans_perte_signalees"]), 1)

    def test_zero_receipts(self):
        original = report()
        original["receipts"] = []
        original["cycles"] = original["pending_acknowledgements"] = 3
        data = availability(self.load(original))
        self.assertEqual(data["cycles_sans_recu"], 3)
        self.assertIsNone(data["fenetre_sans_recu"]["premiere_cloture_utc"])
        self.assertIsNone(data["amorcage"]["troncons_non_observables"])
        data = availability(self.load(original, first=START))
        self.assertEqual(data["fenetre_sans_recu"]["premiere_cloture_utc"],
                         "1970-01-02T00:00:00.000Z")
        self.assertEqual(data["fenetre_sans_recu"]["fin_exclue_utc"],
                         "1970-01-02T00:03:00.000Z")

    def test_capacity_and_register_set(self):
        original = report()
        original["receipts"] = []
        original["cycles"] = original["pending_acknowledgements"] = 4
        with self.assertRaisesRegex(ValueError, "totaux de cycles"):
            self.load(original)
        original = report()
        original["receipts"][3]["register_checks"] = {"entry": "unavailable"}
        with self.assertRaisesRegex(ValueError, "points de comptage"):
            self.load(original)

    def test_invalid_complements_and_balance(self):
        cases = [
            (["up", "up"], "dupliqué"),
            (["aval"], "invalide"),
            (["up", "down"], "complément"),
            ([], "complément"),
        ]
        for sections, error in cases:
            with self.subTest(sections=sections):
                original = report()
                original["receipts"][1]["assessment"]["unobservable_sections"] = sections
                with self.assertRaisesRegex(ValueError, error):
                    self.load(original)
        for width, error in ((-0.01, "bilan hors domaine"), (float("nan"), "non fini"),
                             (True, "nombre attendu")):
            with self.subTest(width=width):
                original = report()
                original["receipts"][1]["assessment"]["balances"]["down"]["half_width_kg_s"] = width
                with self.assertRaisesRegex(ValueError, error):
                    self.load(original)
        original = report()
        original["receipts"][0] = receipt(0, [])
        with self.assertRaisesRegex(ValueError, "bilan présent sur la clôture d’amorçage"):
            self.load(original)

    def test_rejects_bad_chronology(self):
        original = report()
        original["receipts"][1] = receipt(2, ["up"])
        with self.assertRaisesRegex(ValueError, "grille FIFO"):
            self.load(original)
        original = report()
        original["receipts"][0]["received_utc_ms"] -= 3_000
        with self.assertRaisesRegex(ValueError, "antérieure à la clôture"):
            self.load(original)
        original = report()
        original["receipts"][1]["received_utc_ms"] += 90_000
        with self.assertRaisesRegex(ValueError, "ordre des premières réceptions"):
            self.load(original)
        original = report()
        original["receipts"][1]["assessment"]["utc_ms"] += 1
        with self.assertRaisesRegex(ValueError, "heure du diagnostic"):
            self.load(original)

    def test_rejects_inconsistent_counts_or_duplicate_json_keys(self):
        original = report()
        original["pending_acknowledgements"] = 3
        with self.assertRaisesRegex(ValueError, "totaux de cycles"):
            self.load(original)
        self.path.write_text('{"schema":"wrong","schema":"other"}', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "clé JSON dupliquée"):
            read_shift(self.path)

    def test_refusal_produces_no_json(self):
        self.path.write_text("invalid", encoding="utf-8")
        message = StringIO()
        output = StringIO()
        with contextlib.redirect_stderr(message), contextlib.redirect_stdout(output):
            self.assertEqual(main(["rapport", str(self.path)]), 2)
        self.assertIn(self.path.name, message.getvalue())
        self.assertEqual(output.getvalue(), "")
        with self.assertRaisesRegex(ValueError, "campagne incomplète"):
            campaign(self.path.parent)


if __name__ == "__main__":
    unittest.main()
