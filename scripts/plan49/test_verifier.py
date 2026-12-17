"""Contre-tests synthétiques. Aucun résultat de moteur n’est simulé sur site."""

from copy import deepcopy
import math
import unittest

from verifier import COST, CUT, END, HOUR, HOURS, NETWORK, NOMINATION, PROTOCOL, SINKS, STEP, civil_calendar, verify


def fixture():
    stamps = {"A": "a" * 64, "B": "b" * 64}
    def factor(t):
        phase = t / CUT if t < CUT else (t - CUT) / (END - CUT)
        return 2. * (1. + .01 * math.sin(math.tau * phase))

    hours = [factor(h * HOUR) for h in range(HOURS + 1)]
    nominal = [(a + b) * HOUR / 2 for a, b in zip(hours, hours[1:])]
    inputs = {
        "calendar": civil_calendar(), "network_sha256": NETWORK, "base_conditions_sha256": "0" * 64,
        "source_nomination": {"file": "GasLib-40.scn", "sha256": NOMINATION, "fraction": .4,
                              "profile": "nominal_linear_hourly_1pct_per_gas_day"},
        "anchor": {"node": "source_1", "pa_abs": 6_000_000}, "cost": COST.copy(),
        "imposed_injection_kg_s": {"source_2": 1., "source_3": 1.},
        "command": {"station": "compressorStation_4", "configuration": "config_1", "machine": "compressor_4",
                    "rpm": {"A": [7000, 7000], "B": [7000, 6500]}, "ramp_end_s": CUT + HOUR},
        "schedule_sha256": stamps, "withdrawal_knots_kg_s": {s: hours.copy() for s in SINKS},
        "nominal_kg": {s: nominal.copy() for s in SINKS},
    }
    proof = {"inputs": inputs, "opening_kg": 100, "initial_sha256": "0" * 64}
    for name in ("A", "B"):
        times = list(range(STEP, END + STEP, STEP))
        flows = []
        for t in times:
            h, s = divmod(t - STEP, HOUR)
            flows.append(hours[h] + (s + STEP) / HOUR * (hours[h + 1] - hours[h]))
        proof[name] = dict(
            stamp={"network_sha256": NETWORK, "boundaries_sha256": stamps[name]},
            prefix={"end_s": CUT, "steps": 300, "prefix": "c" * 64}, trace_sha256=stamps[name],
            outcome={"equilibrium": {"is_equilibrium": True}}, failures={}, accepted_times_s=times,
            balance={"requested_end_s": END, "last_accepted_time_s": END, "accepted_steps": 588},
            residual_kg=0., final_kg=105., boundary_kg=5.,
            fuel_samples_s_kg_s=[(t, .5) for t in [0, *times]], fuel_kg=[END * .5] * 3,
            measured_kg={s: nominal.copy() for s in SINKS}, withdrawal_kg_s={s: flows.copy() for s in SINKS},
        )
    frozen = {"protocol": PROTOCOL, "inputs": deepcopy(inputs)}
    outcome = {"protocol": PROTOCOL, "evidence": proof, "checks": "complete", "reason": None}
    return frozen, outcome


class Proof(unittest.TestCase):
    def setUp(self):
        self.frozen, self.run = fixture()
        self.baseline = {"pressure_pa_abs": {"source_1": 6_000_000},
                         "mass_injection_kg_s": {"source_2": 1., "source_3": 1., **dict.fromkeys(SINKS, -2.)}}

    def audit(self):
        return verify(self.frozen, self.run, deepcopy(self.run), self.baseline)

    def test_49_hours_has_1421_mass_checks_and_no_cost(self):
        report = self.audit()
        self.assertEqual((report["client_hours"], report["client_instants"]), (1421, 17052))
        self.assertIsNone(report["cost"]["amount_eur"])

    def test_plan_export_carries_only_compact_checked_results(self):
        value = verify(self.frozen, self.run, deepcopy(self.run), self.baseline, for_plan=True)
        self.assertEqual(value["schema_version"], "gazflow-plan49-review/v1")
        self.assertEqual(value["prefix"], self.run["evidence"]["A"]["prefix"])
        self.assertEqual(value["stock_delta_kg"], 0.)
        self.assertEqual(value["service"]["client_hours"], 1421)
        self.assertNotIn("knots_s", value["calendar"])
        self.assertNotIn("accepted_times_s", value["runs"]["B"])
        self.run.update(checks="refused", reason="Arrêt avant J+1")
        refused = verify(self.frozen, self.run, deepcopy(self.run), self.baseline, for_plan=True)
        self.assertEqual(refused["status"], "refused")
        self.assertNotIn("schema_version", refused)

    def test_exact_floats_on_grid_and_fractional_shift(self):
        for name in ("A", "B"):
            run = self.run["evidence"][name]
            run["accepted_times_s"] = list(map(float, run["accepted_times_s"]))
        self.assertEqual(self.audit()["client_instants"], 17052)
        self.run["evidence"]["B"]["accepted_times_s"][311] += .5
        with self.assertRaisesRegex(ValueError, "grille de pas"):
            self.audit()

    def test_civil_calendar_refuses_fixed_utc_offset(self):
        self.frozen["inputs"]["calendar"]["j1_utc"] = "2025-10-26T04:00:00Z"
        with self.assertRaisesRegex(ValueError, "Calendrier physique"):
            self.audit()

    def test_refuses_a_schedule_at_another_nomination_level(self):
        inputs = self.frozen["inputs"]
        for field in ("withdrawal_knots_kg_s", "nominal_kg"):
            inputs[field]["sink_12"] = [q * .99 for q in inputs[field]["sink_12"]]
        with self.assertRaisesRegex(ValueError, "Profil de nomination modifié"):
            self.audit()

    def test_rejects_reset_in_concatenated_runs(self):
        self.run["evidence"]["B"]["accepted_times_s"][300] = STEP
        with self.assertRaisesRegex(ValueError, "grille de pas"):
            self.audit()

    def test_compensating_clients_and_missing_delivery_are_refused(self):
        masses = self.run["evidence"]["B"]["measured_kg"]
        masses["sink_12"][20] += 1e-4
        masses["sink_13"][20] -= 1e-4
        with self.assertRaisesRegex(ValueError, "Service différent.*heure physique 21"):
            self.audit()
        masses["sink_12"][20] = None
        with self.assertRaisesRegex(ValueError, "Service différent"):
            self.audit()

    def test_position_of_compensating_pointwise_errors(self):
        for name, increment in (("A", -.75e-8), ("B", .75e-8)):
            self.run["evidence"][name]["withdrawal_kg_s"]["sink_12"][327] += increment
        with self.assertRaisesRegex(ValueError, "Débit différent.*98400"):
            self.audit()

    def test_refuses_a_rewritten_past(self):
        self.run["evidence"]["B"]["prefix"]["prefix"] = "d" * 64
        with self.assertRaisesRegex(ValueError, "Passé modifié"):
            self.audit()

    def test_no_credit_for_stock_drawdown_or_invented_price(self):
        run = self.run["evidence"]["B"]
        run["final_kg"] = 99.
        run["boundary_kg"] = -1.
        with self.assertRaisesRegex(ValueError, "stock sous le stock initial"):
            self.audit()
        self.frozen["inputs"]["cost"]["purchase_eur_per_kg"] = {"source_1": 0.}
        with self.assertRaisesRegex(ValueError, "coût modifiée"):
            self.audit()

    def test_replay_disagreement_blocks_readout(self):
        after = deepcopy(self.run)
        after["evidence"]["B"]["trace_sha256"] = "f" * 64
        with self.assertRaisesRegex(ValueError, "journaux de calcul divergent"):
            verify(self.frozen, self.run, after, self.baseline)

    def test_repeated_refusal_stays_a_refusal(self):
        self.run.update(checks="refused", reason="Arrêt avant J+1")
        self.run["evidence"]["B"]["failures"] = {"interrupted": 45_000}
        report = self.audit()
        self.assertEqual(report["status"], "refused")
        self.assertEqual(report["failures"]["B"]["interrupted"], 45_000)
