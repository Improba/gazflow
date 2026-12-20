"""Oracles analytiques et contre-épreuves du compte d'achats de 49 heures."""

from copy import deepcopy
from math import fsum
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from achats import audit, check_tariff, integrals
from test_verifier import fixture
from verifier import CUT, END, SINKS, STEP, load_json, read_record


class Achats(unittest.TestCase):
    def setUp(self):
        self.tariff = load_json(Path(__file__).with_name("tarif-synthetique.json").read_bytes())
        self.frozen, self.run = fixture()
        self.baseline = {"pressure_pa_abs": {"source_1": 6_000_000},
                         "mass_injection_kg_s": {"source_2": 1., "source_3": 1., **dict.fromkeys(SINKS, -2.)}}
        self.model = {"model_options": {"quality": False}, "solver_options": {"integrator": "tr_bdf2"}}
        self.a, self.b = (self.run["evidence"][name] for name in ("A", "B"))
        for run in (self.a, self.b):
            run["stamp"].update(deepcopy(self.model), eos_evaluation="direct")
            margin = {"observed_steps": 588, "violated_steps": 0, "min_si": 1.}
            run["balance"].update(stations={"compressorStation_4": {"margins": [margin]}},
                                  residual={"coverage": {"complete": 588}, "signed_kg": 0.})
            run["supply_samples"] = []
            starts = [2., *run["withdrawal_kg_s"]["sink_1"]]
            for i, t in enumerate([0, *run["accepted_times_s"]]):
                # 29 equal loads. Separate inlet supplies CS4 gross of its own fuel.
                fuel = .25 if run is self.b and t > CUT else .5
                run["fuel_samples_s_kg_s"][i] = (t, fuel)
                anchor = 29 * starts[i] + fuel - 2 + 5 / END
                run["supply_samples"].append({
                    "time_s": t, "linepack_kg": 100 + 5 * t / END, "boundary_kg": 5 * t / END,
                    "injection_kg_s": {"source_1": anchor, "source_2": 1., "source_3": 1.},
                    "anchor_pa_abs": 6_000_000, "pipe_1_inlet_kg_s": anchor,
                    "cs4_inlet_kg_s": 1., "cs4_outlet_kg_s": 1 - fuel, "cs4_electrical_input_w": 0,
                })
            run["fuel_kg"] = list(integrals([q for _, q in run["fuel_samples_s_kg_s"]]).values())

    def audit(self):
        return audit(self.frozen, self.run, deepcopy(self.run), self.baseline, self.model, self.tariff)

    def test_two_tariffs_repeat_hour_no_second_fuel_charge(self):
        self.tariff["periods"][1]["operating_eur"] = 3
        report = self.audit()
        a = report["runs"]["A"]
        # The sampled sine integrates to zero on each civil day.
        daily = 56.5 + 5 / END
        expected = CUT * (daily * .43 + .40 + .47) + (END - CUT) * (daily * .50 + .44 + .46) + 3
        self.assertAlmostEqual(a["amount_eur"]["trapezoid"], expected)
        self.assertAlmostEqual(fsum(a["purchase_eur"].values()) + 3, expected)
        self.assertAlmostEqual(a["fuel_kg"], END * .5)
        self.assertAlmostEqual(a["external_error_kg"], 0)
        self.assertEqual(len(a["hourly"]), 49)
        self.assertEqual([a["hourly"][h]["start_s"] for h in (20, 21)], [72_000, 75_600])
        self.assertAlmostEqual(report["savings_eur"], .50 * .25 * (END - CUT - STEP / 2))

    def test_old_balance_does_not_replace_an_observation(self):
        for run in (self.a, self.b):
            del run["supply_samples"]
        report = self.audit()
        self.assertEqual(report["status"], "unavailable")
        self.assertAlmostEqual(report["implied_unobserved_kg"]["A"], 56.5 * END + 5)
        self.assertNotIn("runs", report)
        self.assertIsNone(report["savings_eur"])

    def test_missing_duplicated_or_improperly_dated_inputs(self):
        bad = self.tariff["periods"][0]
        for field, value in (("end_utc", "2025-10-26T04:00:00Z"), ("operating_eur", False),
                             ("electricity_eur_per_mwh", None), ("eur_per_kg", {"source_2": 1, "source_3": 1}),
                             ("eur_per_kg", dict(bad["eur_per_kg"], source_1=-.1))):
            with self.subTest(field=field), self.assertRaises(ValueError):
                copy = deepcopy(self.tariff)
                copy["periods"][0][field] = value
                check_tariff(copy)
        with self.assertRaisesRegex(ValueError, "dupliquée"):
            load_json('{"source_1": 0.1, "source_1": 0.2}')
        with TemporaryDirectory() as folder:
            log = Path(folder) / "journal"
            log.write_text('PLAN49-RUN {"protocol":"gazflow-plan49/v1"}\n', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "incomplet"):
                read_record(log, "PLAN49-RUN", successful_test=True)

    def test_origin_time_station_and_stock(self):
        row = self.b["supply_samples"][309]
        for key, replacement in (
            ("time_s", row["time_s"] + .5), ("anchor_pa_abs", 5_000_000),
            ("pipe_1_inlet_kg_s", None), ("cs4_inlet_kg_s", .9), ("cs4_outlet_kg_s", .5),
            ("cs4_electrical_input_w", 1), ("linepack_kg", 101), ("boundary_kg", 0),
            ("injection_kg_s", dict(row["injection_kg_s"], source_1=-2)),
            ("injection_kg_s", dict(row["injection_kg_s"], source_2=.99, source_3=1.01)),
        ):
            with self.subTest(key=key):
                before, row[key] = row[key], replacement
                with self.assertRaises(ValueError):
                    self.audit()
                row[key] = before
        del self.b["supply_samples"][21 * 12]
        with self.assertRaisesRegex(ValueError, "Historique"):
            self.audit()

    def move_anchor(self, index, deviation):
        sample = self.b["supply_samples"][index]
        sample["injection_kg_s"]["source_1"] += deviation
        sample["pipe_1_inlet_kg_s"] += deviation

    def test_past_includes_decision_and_model_is_checked(self):
        self.move_anchor(CUT // STEP, 1.e-6)
        with self.assertRaisesRegex(ValueError, "coupure"):
            self.audit()
        self.b["stamp"]["model_options"]["quality"] = True
        with self.assertRaisesRegex(ValueError, "Modèle"):
            self.audit()

    def test_hourly_and_global_closure(self):
        self.move_anchor(310, .01)
        self.move_anchor(330, -.01)
        with self.assertRaisesRegex(ValueError, "heure 26"):
            self.audit()
        self.move_anchor(310, -.008)
        self.move_anchor(330, .012)
        with self.assertRaisesRegex(ValueError, "sur 49 h"):
            self.audit()

    def test_service_and_terminal_stock(self):
        self.b["measured_kg"]["sink_1"][25] += 1
        self.b["measured_kg"]["sink_2"][25] -= 1
        with self.assertRaisesRegex(ValueError, "Service différent"):
            self.audit()
        self.b["measured_kg"] = deepcopy(self.a["measured_kg"])
        self.b.update(final_kg=104, boundary_kg=4)
        self.b["supply_samples"][-1].update(linepack_kg=104, boundary_kg=4)
        self.move_anchor(-1, -2 / STEP)
        report = self.audit()
        self.assertIsNone(report["savings_eur"])
        self.assertEqual(report["reason"], "lower_closing_stock_in_B")

    def test_overlap_disables_saving(self):
        self.tariff["periods"][1]["eur_per_kg"]["source_1"] = 0
        report = self.audit()
        self.assertIsNone(report["savings_eur"])
        self.assertEqual(report["reason"], "no_robust_saving_in_B")
