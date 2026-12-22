"""Contrôles des résultats publiés, sans réseau ni corpus de simulation."""
import json
from hashlib import sha256
from pathlib import Path
from unittest import TestCase

HERE = Path(__file__).resolve().parent
DEFECTS = ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg")


def read(name):
    return json.loads((HERE / name).read_bytes())


class Published(TestCase):
    def assert_protocol(self, report, suffix):
        fingerprint = sha256((HERE / f"protocole{suffix}.json").read_bytes()).hexdigest()
        self.assertEqual(report["protocol_sha256"], fingerprint)

    def test_midnight(self):
        additional = read("rapport_b.json")
        for key, kg, pa in [("review", 10.48, 36.02), ("review2", 65.29, 110.39)]:
            run = additional[key]
            self.assert_protocol(run, "_b")
            self.assertEqual(run["hidden_pressures"], 566)
            self.assertTrue(run["better_than_nominal_archive"])
            self.assertTrue(run["better_than_own_checkpoint"])
            self.assertFalse(all(run["passes_replan42_state_limits"].values()))
            estimate = run["midnight_errors"]["estimate"]
            self.assertAlmostEqual(estimate["linepack_kg"], kg, places=2)
            self.assertAlmostEqual(estimate["max_hidden_pressure_pa"], pa, places=2)
            for segment in ("estimate", "truth"):
                for defect in DEFECTS:
                    self.assertLessEqual(abs(run[segment][defect]), 1e-7)

    def check_run(self, suffix):
        report = read(f"rapport{suffix}.json")
        self.assert_protocol(report, suffix)
        failures = []
        for phase, prefix in [("forecast", ""), ("actual", "actual_")]:
            result = report[phase]
            service = result["service_j2"]
            self.assertEqual((service["exit_count"], service["active_exits"]), (129, 24))
            self.assertEqual(service["max_flow_delta_kg_s"], 0)
            for k in DEFECTS:
                self.assertLessEqual(abs(result["day1"][k]), 1e-7)
            for plan in ("hold", "quarter"):
                a, b, full = result["day1"], result["day2"][plan], result["full"][plan]
                self.assertEqual(a["closing_kg"], b["opening_kg"])
                self.assertLessEqual(abs(full["change_kg"]), 1.)
                for k in DEFECTS:
                    self.assertAlmostEqual(a[k] + b[k], full[k], delta=1e-16)
                    for length, period in [("J2", b), ("48h", full)]:
                        if abs(period[k]) > 1e-7:
                            failures.append(f"{prefix}{plan}/{length}/{k}")
        self.assertCountEqual(failures, report["failures"])
        self.assertEqual(report["validated"], not failures)
        self.assertEqual(report["scoring"] is None, bool(failures))
        return report

    def test_original_and_strict(self):
        first = self.check_run("")
        strict = self.check_run("_c")
        self.assertEqual(len(first["failures"]), 12)
        self.assertEqual(len(strict["failures"]), 6)
        self.assertTrue(all(reason.startswith("hold/") for reason in strict["failures"]))
        hold, quarter = (strict["actual"]["day2"][p] for p in ("hold", "quarter"))
        self.assertEqual(hold["extra_delivery_kg"], 20212.5)
        for rate, expected in [(0, 37.74), (0.02, -2.81)]:
            def price(account):
                return (0.50 * (account["supply_kg"] - account["change_kg"])
                        + rate * account["premium_supply_kg"])
            self.assertAlmostEqual(price(hold) - price(quarter), expected, places=2)

    def test_retrospective(self):
        improved = self.check_run("_d")
        strict = read("rapport_c.json")
        self.assertEqual(improved["actual"], strict["actual"])
        self.assertEqual(improved["failures"], strict["failures"])
        for plan in ("hold", "quarter"):
            estimated = improved["forecast"]["day2"][plan]["extra_delivery_kg"]
            actual = improved["actual"]["day2"][plan]["extra_delivery_kg"]
            self.assertAlmostEqual(actual - estimated, 16183.95, places=2)
        for report in (strict, improved):
            rankings = report["forecast_choice"]["rankings"]
            self.assertEqual([r["nominal"] for r in rankings], ["quarter", "hold"])
            self.assertIsNone(rankings[1]["dominant"])

    def test_refined_plans(self):
        early = read("hold.json")
        self.assert_protocol(early, "_e")
        self.assertTrue(early["validated"])
        normal = self.check_run("_e")
        combined = self.check_run("_f")
        self.assertEqual(normal["actual"], combined["actual"])
        for name, early_result in early["executions"].items():
            self.assertEqual(normal["executions"][name]["samples_sha256"],
                             early_result["samples_sha256"])
        strict = read("rapport_c.json")
        alternative = read("rapport_d.json")
        for report in (normal, combined):
            self.assertTrue(report["validated"])
            self.assertEqual(len(report["executions"]), 7)
            for name, result in report["executions"].items():
                other = (alternative if report is combined and name in ("estimate", "hold", "quarter")
                         else strict)
                self.assertEqual(result["changes"], 0)
                self.assertIsNone(result["first_change"])
                self.assertLessEqual(result["max_setpoint_residual_kg_s"], 1e-6)
                self.assertEqual(result["schedule_sha256"], other["executions"][name]["schedule_sha256"])
            self.assertEqual(len(report["scoring"]), 2)
            for item, best in zip(report["scoring"], ("quarter", "hold"), strict=True):
                self.assertEqual(item["nominal"], best)
                self.assertEqual(item["regrets_eur"]["nominal"], 0)
                self.assertEqual(item["regrets_eur"]["minimax"], 0)
        self.assertIsNone(combined["scoring"][1]["dominant"])
        self.assertFalse(all(combined["passes_replan42_state_limits"].values()))
