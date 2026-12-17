"""Contre-exemples synthétiques pour la lecture de la paire, sans calcul hydraulique."""
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from hashlib import sha256

from controle import COVERAGE_KEYS, CUT, DAY, FLOW, GRID, decide, end_flows, nominal, review, service


def fixture(expected, flows, network, model):
    def day(second):
        rates = [(t, 0.5 if not second or t <= CUT else 0.25) for t in range(0, DAY + 1, 300)]
        left = sum(300 * q for _, q in rates[:-1])
        right = sum(300 * q for _, q in rates[1:])
        net = 300 if second else 200
        cover = {"coverage": {"complete": 288}}
        return {
            "stamp": {"network_sha256": network, "boundaries_sha256": ("b" if second else "a") * 64,
                      **{key: model[key] for key in ("model_options", "solver_options")}, "eos_evaluation": "direct"},
            "prefix": {"prefix": "c" * 64, "steps": 144, "end_s": CUT},
            "trace_sha256": ("e" if second else "d") * 64,
            "outcome": {"equilibrium": {"is_equilibrium": True}}, "failures": {}, "margins": {},
            "balance": {"initial_time_s": 0, "requested_end_s": DAY, "last_accepted_time_s": DAY,
                        "accepted_steps": 288, "accepted": dict.fromkeys(COVERAGE_KEYS, cover),
                        "initial": {"linepack_kg": {"min": {"value": 1000}, "max": {"value": 1000}}},
                        "residual": {**cover, "signed_kg": 0, "absolute_kg": 0},
                        "stations": {"compressorStation_4": {"margins": [
                            {"observed_steps": 288, "violated_steps": 0, "min_si": 10}]}}},
            "boundary_kg": net, "residual_kg": 0, "final_kg": 1000 + net,
            "measured_kg": deepcopy(expected), "covered_slots": 696, "max_flow_error_kg_s": 0,
            "accepted_times_s": list(GRID), "withdrawal_kg_s": deepcopy(flows),
            "fuel_samples_s_kg_s": rates, "fuel_kg": [left, right, (left + right) / 2],
        }

    return {"protocol": "b14-pair40/v1", "cut_s": CUT, "ramp_end_s": CUT + 3600,
            "rpm": {"A": [7000, 7000], "B": [7000, 6500]}, "initial_sha256": "f" * 64,
            "nominal_kg": deepcopy(expected), "opening_kg": 1000,
            "fuel_methods": ["left", "right", "trapezoid"], "A": day(False), "B": day(True)}


def log(path, payload, ok):
    result = "ok. 1 passed; 0 failed" if ok else "FAILED. 0 passed; 1 failed"
    path.write_text("test pair40::compare_days ... B14-PAIR40 " + json.dumps(payload) +
                    f"\n\ntest result: {result}; 0 ignored; 0 measured; 4 filtered out; finished in 1.00s\n")


class PairTests(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.nominal = Path(folder.name) / "journees.b14"
        profiles = {f"sink_{n}": {"interpolation": "linear", "points": [
            {"time_s": h * 3600, "value": -(1 + n / 30 + h / 60)} for h in range(25)]}
                    for n in range(1, 30)}
        data = {"schema_version": "gazflow-active-day/v1", "duration_s": DAY,
                "model": {"model_options": {}, "solver_options": {}},
                "studies": [{"network_sha256": "1" * 64, "size": 40, "variant": "nominal",
                             "boundary_profiles": {"mass_injection_kg_s": profiles}}]}
        self.nominal.write_bytes(json.dumps(data).encode())
        stamp = patch("controle.NOMINAL_SHA", sha256(self.nominal.read_bytes()).hexdigest())
        stamp.start()
        self.addCleanup(stamp.stop)
        self.expected, self.flows, self.network, self.model = nominal(self.nominal)
        self.evidence = fixture(self.expected, self.flows, self.network, self.model)

    def test_refuse_modified_profile_before_reading_any_balance(self):
        self.nominal.write_bytes(self.nominal.read_bytes() + b" ")
        with self.assertRaisesRegex(ValueError, "Empreinte du fichier"):
            nominal(self.nominal)

    def decide(self, evidence):
        return decide(evidence, self.expected, self.flows, self.network, self.model)

    def test_signed_losses_compensate_in_total_but_still_refuse_the_pair(self):
        a = self.evidence["A"]["measured_kg"]
        b = self.evidence["B"]["measured_kg"]
        b["sink_1"][4] += .01
        b["sink_2"][4] -= .01
        self.assertAlmostEqual(sum(map(sum, a.values())), sum(map(sum, b.values())), places=6)
        reason, checked, error = service(self.expected, a, b)
        self.assertEqual(reason, "service différent pour sink_1 à 5 h")
        self.assertEqual(checked, 696)
        self.assertAlmostEqual(error["A_B_kg"], .01)
        self.assertEqual(self.decide(self.evidence)[:2], (None, reason))

    def test_each_day_may_pass_target_while_their_pair_disagrees(self):
        a, b = [self.evidence[key]["measured_kg"] for key in ("A", "B")]
        a["sink_1"][0] += .75e-6
        b["sink_1"][0] -= .75e-6
        reason, _, error = service(self.expected, a, b)
        self.assertLessEqual(max(error["A_kg"], error["B_kg"]), 1e-6)
        self.assertGreater(error["A_B_kg"], 1e-6)
        self.assertIn("sink_1", reason)

    def test_opposed_end_of_step_withdrawals_refuse_the_pair(self):
        a, b = [self.evidence[key] for key in ("A", "B")]
        index = 145
        a["withdrawal_kg_s"]["sink_1"][index] += 0.75e-8
        b["withdrawal_kg_s"]["sink_1"][index] -= 0.75e-8
        reason, checked, error = end_flows(self.flows, a, b)
        self.assertEqual(checked, 8352)
        self.assertLessEqual(max(error["A_kg_s"], error["B_kg_s"]), FLOW)
        self.assertGreater(error["A_B_kg_s"], FLOW)
        self.assertTrue(reason.startswith(f"débits différents pour sink_1 à {GRID[index]} s"))
        winner, independent_reason, details = self.decide(self.evidence)
        self.assertIsNone(winner)
        self.assertEqual(independent_reason, reason)
        self.assertEqual(details["points_service_verifies"], 696)
        self.assertIsNone(details["premier_ecart_service"])
        with TemporaryDirectory() as name:
            first, second = [Path(name) / f"{label}.log" for label in ("first", "second")]
            one = {"evidence": self.evidence, "preferred": None, "reason": reason,
                   "replay": "pending", "replay_error": None}
            log(first, one, False)
            log(second, one | {"replay": "matched"}, False)
            self.assertEqual(review(first, second, self.nominal)["statut"], "classement ouvert")
            log(first, one | {"reason": None}, True)
            log(second, one | {"replay": "matched", "reason": None, "preferred": "B"}, True)
            with self.assertRaisesRegex(ValueError, "Verdict journalisé différent"):
                review(first, second, self.nominal)

    def test_missing_time_or_withdrawal_cannot_complete_the_grid(self):
        a, b = [self.evidence[key] for key in ("A", "B")]
        b["accepted_times_s"][145] += 1
        self.assertEqual(end_flows(self.flows, a, b)[0],
                         "les deux séries de débits doivent couvrir les 288 fins de pas de 300 s")
        b["accepted_times_s"] = list(GRID)
        b["withdrawal_kg_s"]["sink_1"][145] = None
        reason, checked, _ = end_flows(self.flows, a, b)
        self.assertEqual(reason, f"débit absent pour sink_1 à {GRID[145]} s")
        self.assertEqual(checked, 8351)

    def test_equal_withdrawals_still_need_to_match_the_frozen_nomination(self):
        a, b = [self.evidence[key] for key in ("A", "B")]
        for day in (a, b):
            day["withdrawal_kg_s"]["sink_1"][145] += 2e-8
        reason, _, error = end_flows(self.flows, a, b)
        self.assertEqual(error["A_B_kg_s"], 0)
        self.assertGreater(min(error["A_kg_s"], error["B_kg_s"]), FLOW)
        self.assertEqual(reason, f"débit hors consigne nominale pour sink_1 à {GRID[145]} s")

    def test_reported_fuel_and_stocks_cannot_shadow_their_sources(self):
        self.assertEqual(self.decide(self.evidence)[0], "B")
        old = deepcopy(self.evidence)
        self.evidence["B"]["fuel_kg"][1] -= .01
        with self.assertRaisesRegex(ValueError, "trois estimations"):
            self.decide(self.evidence)
        old["B"]["final_kg"] = 1100
        old["B"]["boundary_kg"] = 100
        self.assertEqual(self.decide(old)[:2],
                         (None, "stock final moindre avec moins de combustible"))

    def test_duplicated_or_changed_pass_cannot_establish_a_preference(self):
        with TemporaryDirectory() as name:
            first, second = [Path(name) / f"{label}.log" for label in ("first", "second")]
            one = {"evidence": self.evidence, "preferred": None, "reason": None, "replay": "pending", "replay_error": None}
            two = one | {"preferred": "B", "replay": "matched"}
            log(first, one, True)
            log(second, two, True)
            self.assertEqual(review(first, second, self.nominal)["préférence"], "B")
            changed = deepcopy(two)
            changed["evidence"]["B"]["prefix"]["prefix"] = "0" * 64
            log(second, changed, True)
            with self.assertRaisesRegex(ValueError, "concordent"):
                review(first, second, self.nominal)
            log(second, two, True)
            first.write_text(first.read_text() * 2)
            with self.assertRaisesRegex(ValueError, "ambigu"):
                review(first, second, self.nominal)

    def test_no_preference_with_a_concordant_refusal(self):
        self.evidence["B"]["failures"]["sink_15/hourly_mass"] = 3600
        with TemporaryDirectory() as name:
            first, second = [Path(name) / f"{label}.log" for label in ("first", "second")]
            one = {"evidence": self.evidence, "preferred": None, "reason": "refus dans A.failures ou B.failures",
                   "replay": "pending", "replay_error": None}
            log(first, one, False)
            log(second, one | {"replay": "matched"}, False)
            self.assertEqual(review(first, second, self.nominal)["statut"], "classement ouvert")


if __name__ == "__main__":
    unittest.main()
