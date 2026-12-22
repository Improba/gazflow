"""Relecture des rapports publiés sans journaux, corpus externe ou calcul du moteur."""
from hashlib import sha256
import json
from pathlib import Path
from unittest import TestCase

HERE = Path(__file__).resolve().parent
LIMITS = ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg")


def read(path):
    return json.loads((HERE / path).read_bytes())


class Evidence(TestCase):
    def test_replay(self):
        for suffix, result in read("comparaison.json").items():
            historical = read(f"../replan49/rapport_{suffix}.json")
            self.assertTrue(result["validated"])
            self.assertTrue(result["same_report_except_timings"])
            self.assertTrue(result["identical_archives"])
            self.assertTrue(result["identical_logs_except_telemetry"])
            self.assertEqual(result["report_differences"], [])
            self.assertEqual(result["logs"].keys(), historical["executions"].keys())
            for key, log in result["logs"].items():
                self.assertTrue(log["same_samples_sha256"] and log["identical_scientific_content"])
                self.assertIsNone(log["first_difference_line"])
            for pair in result["archives"].values():
                self.assertEqual(pair["historical_sha256"], pair["replay_sha256"])
            self.assertEqual(historical["choice_sha256"], result["archives"]["choice.json"]["replay_sha256"])

    def test_common_history(self):
        a, b = read("rapport.json"), read("diagnostic.json")
        for key in ("steady_sha256", "readings_sha256", "fit", "midnight_errors", "choice_sha256",
                    "forecast_choice", "linepack_kg"):
            self.assertEqual(a[key], b[key])
        self.assertEqual(a["actual"]["day1"], b["actual"]["day1"])
        for name, run in a["executions"].items():
            other = b["executions"][name]
            self.assertEqual(run["archive_sha256"], other["archive_sha256"])
            self.assertEqual(run["first_3h_sha256"], other["first_3h_sha256"])
            if name.startswith("actual_"):
                self.assertNotEqual(run["samples_sha256"], other["samples_sha256"])
            else:
                self.assertEqual(run, other)
        self.assertTrue(all(a["better_than_persistence"].values()))
        self.assertFalse(all(a["passes_replan42_state_limits"].values()))

    def check_periods(self, report):
        failures = []
        for label, prefix in (("forecast", ""), ("actual", "actual_")):
            group = report[label]
            service = group["service_j2"]
            self.assertEqual((service["exit_count"], service["active_exits"]), (129, 24))
            self.assertLessEqual(service["max_flow_delta_kg_s"], 1e-8)
            self.assertLessEqual(service["max_hourly_delta_kg"], 1e-6)
            first = group["day1"]
            self.assertFalse(first["failures"])
            for plan in ("hold", "quarter"):
                second, both = group["day2"][plan], group["full"][plan]
                self.assertAlmostEqual(second["extra_delivery_kg"], 20231.25 if prefix else 4028.55)
                self.assertEqual(first["closing_kg"], second["opening_kg"])
                self.assertEqual(second["closing_kg"], both["closing_kg"])
                for key in LIMITS:
                    self.assertLessEqual(abs(first[key]), 1e-7)
                    self.assertAlmostEqual(first[key]+second[key], both[key], delta=1e-16)
                    for length, period in (("J2", second), ("48h", both)):
                        if abs(period[key]) > 1e-7:
                            failures.append(f"{prefix}{plan}/{length}/{key}")
                for unit in ("kg", "mwh_pcs"):
                    self.assertGreaterEqual(both["closing_"+unit], both["opening_"+unit])
                self.assertLessEqual(abs(both["change_kg"]), 1.)
                for part in (first, second, both):
                    self.assertLessEqual(abs(part["balance_kg"]), 1e-4)
        self.assertCountEqual(failures, report["failures"])
        self.assertEqual(report["validated"], not failures)
        self.assertEqual(report["scoring"] is None, bool(failures))

    def test_grid_decisions(self):
        report, tracking = read("rapport.json"), read("suivi.json")
        raw = (HERE / "protocole.json").read_bytes()
        self.assertEqual(report["protocol_sha256"], sha256(raw).hexdigest())
        for key in ("protocol_sha256", "choice_sha256", "validated"):
            self.assertEqual(tracking[key], report[key])
        for name, n in {"day1": 216, "estimate": 72, "truth": 144, "hold": 288, "quarter": 288,
                        "actual_hold": 576, "actual_quarter": 576}.items():
            run = report["executions"][name]
            self.assertEqual(run["steps"], n)
            self.assertEqual(run["dt_s"], 150 if n in (144, 576) else 300)
            self.assertLessEqual(run["max_setpoint_residual_kg_s"], 1e-6)
            self.assertLessEqual(run["max_node_error_kg_s"], 1e-6)
            self.assertLessEqual(run["max_cell_error_kg_s"], 1e-6)
            if n in (144, 576):
                self.assertEqual(run["mode_mismatches_at_common_steps"], 0)
        self.check_periods(report)
        self.assertEqual(tracking["common_steps"], 288)
        for plan in ("hold", "quarter"):
            demand = tracking["plans"][plan]["forecast"]["demand_kg_s"]
            self.assertAlmostEqual(demand["maximum"], 1.25)
        if report["validated"]:
            plans = report["actual"]["day2"]
            for choice, score in zip(report["forecast_choice"]["rankings"], report["scoring"], strict=True):
                price = score["premium_eur_kg"]
                self.assertEqual(price, choice["premium_eur_kg"])
                costs = {k: .5*(v["supply_kg"]-v["change_kg"]) + price*v["premium_supply_kg"]
                         for k, v in plans.items()}
                self.assertAlmostEqual(score["hold_minus_quarter_eur"], costs["hold"]-costs["quarter"],
                                       delta=score["numerical_floor_eur"])
                for rule in ("nominal", "minimax"):
                    regret = costs[choice[rule]]-min(costs.values())
                    self.assertAlmostEqual(score["regrets_eur"][rule], regret)

    def test_retrospective_switch_in_price_band(self):
        from choix50 import compare
        report = read("rapport.json")
        self.assertTrue(report["validated"])
        premium = .018614
        prices = report["forecast_choice"]["rankings"]
        self.assertNotIn(premium, [row["premium_eur_kg"] for row in prices])
        lo, hi = prices[-1]["price_band_eur_kg"]
        self.assertLess(lo, premium)
        self.assertLess(premium, hi)
        for label, winner, expected in (("forecast", "quarter", .003345), ("actual", "hold", -.001608)):
            a, b = [report[label]["day2"][p] for p in ("hold", "quarter")]
            result = compare(a, b, premium)
            gap = .5*(a["supply_kg"]-a["change_kg"]-b["supply_kg"]+b["change_kg"])
            gap += premium*(a["premium_supply_kg"]-b["premium_supply_kg"])
            self.assertEqual(result["nominal"], winner)
            self.assertGreater(abs(gap), result["numerical_floor_eur"])
            self.assertAlmostEqual(gap, expected, places=6)

    def test_provenance(self):
        record = read("provenance.json")
        source = record["source_sha256"]
        self.assertEqual(source["newton.rs"], record["engine_snapshot"]["newton_sha256"])
        for key in ("newton_49_sans_correctif_sha256", "newton_49e_f_avec_correctif_sha256"):
            self.assertNotEqual(source["newton.rs"], record["engine_snapshot"][key])
        for file in ("mesures50.py", "choix50.py", "controle50.py", "suivi50.py", "compare50.py",
                     "protocole.json", "protocole_b.json", "replan50.patch", "replan50b.patch",
                     "diagnostic_b.patch", "grille50b.py"):
            self.assertEqual(sha256((HERE/file).read_bytes()).hexdigest(), source[file])
        self.assertEqual(record["executions_sha256"]["c12-582.jsonl"], read("rapport.json")["steady_sha256"])

    def test_mode_change_remains_rejected(self):
        diagnostic = read("diagnostic.json")
        grid = read("grille.json")
        self.assertFalse(diagnostic["validated"])
        self.assertTrue(diagnostic["diagnostic_only"])
        self.assertIsNone(diagnostic["scoring"])
        self.assertEqual(diagnostic["protocol_sha256"],
                         sha256((HERE/"protocole_b.json").read_bytes()).hexdigest())
        returns = []
        for plan in ("hold", "quarter"):
            name = "actual_"+plan
            self.assertIn(name+"/grid", diagnostic["failures"])
            run = grid[name]
            self.assertEqual(run["samples_sha256"], diagnostic["executions"][name]["samples_sha256"])
            self.assertEqual(run["protocol_sha256"], diagnostic["protocol_sha256"])
            self.assertEqual(run["expected_steps"], 576)
            self.assertEqual(run["complete"]["steps"], 578)
            self.assertEqual(run["complete"]["stages"], 580)
            self.assertEqual(run["complete"]["rejected"], 2)
            self.assertEqual(run["complete"]["reductions"], [])
            self.assertEqual(len(run["off_grid_s"])-len(run["missing_s"]), 2)
            self.assertEqual(len(set(run["off_grid_s"])), len(run["off_grid_s"]))
            self.assertTrue(all(x % 150 for x in run["off_grid_s"]))
            self.assertTrue(all(x % 150 == 0 for x in run["missing_s"]))
            opening, closing = run["mode_changes"]
            for change in (opening, closing):
                self.assertEqual(change["device"], "controlValve_6")
                self.assertIn(change["time_s"], run["off_grid_s"])
            self.assertEqual(opening["after"]["mode"]["pressure"], "wide_open")
            self.assertEqual(closing["after"]["mode"]["pressure"], "regulating")
            returns.append(closing["time_s"])
            compared = diagnostic["errors_at_common_times"][plan]
            self.assertEqual(compared["count"], 288-sum(t % 300 == 0 for t in run["missing_s"]))
            self.assertAlmostEqual(compared["demand_kg_s"]["maximum"], 5.25)
        self.assertAlmostEqual(returns[0]-returns[1], 300)
        actual = diagnostic["actual"]
        hold, quarter = [actual["day2"][k] for k in ("hold", "quarter")]
        self.assertCountEqual(diagnostic["failures"], [
            "actual_hold/grid", "actual_hold/modes", "actual_quarter/grid", "actual_quarter/modes",
            "actual_hold/J2/solver_balance_kg", "actual_hold/J2/summed_errors_kg"])
        for key in LIMITS:
            self.assertLessEqual(abs(quarter[key]), 1e-7)
            self.assertEqual(abs(hold[key]) > 1e-7, key != "independent_defect_kg")
        self.assertEqual(hold["delivery_kg"], quarter["delivery_kg"])
        self.assertLessEqual(actual["service_j2"]["max_hourly_delta_kg"], 1e-6)
        for item in diagnostic["raw_cost_diagnostics"]:
            gap = .5*(hold["supply_kg"]-hold["change_kg"]-quarter["supply_kg"]+quarter["change_kg"])
            gap += item["premium_eur_kg"]*(hold["premium_supply_kg"]-quarter["premium_supply_kg"])
            self.assertAlmostEqual(gap, item["hold_minus_quarter_eur"])
            self.assertAlmostEqual(gap, item["fuel_plus_premium_delta_eur"], delta=1e-4)
