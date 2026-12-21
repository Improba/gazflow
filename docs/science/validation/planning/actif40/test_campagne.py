"""Contrôles du banc continu, sans fichiers GasLib ni outil de calcul."""
import unittest
from io import BytesIO
from unittest.mock import Mock

import campagne as c


def trajectory():
    return [dict(t=i*c.DT, supply_kg_s=8, fuel_kg_s=1, served_kg_s=7,
                 power_w=c.ref.PCI, shaft_w=1e6, stock_kg=10,
                 step_error_kg=0., cumulative_error_kg=0., external=c.D(0))
            for i in range(1, c.END//c.DT+1)]


def pair():
    runs = {}
    for trial in c.TRIALS:
        rows = trajectory()
        total = c.totals(rows, 10, 0., c.D(0))
        runs[trial] = dict(failures=[], hourly=c.hourly(rows), full=total,
                           day1=total.copy(), day2=total.copy())
    return runs


class Controls(unittest.TestCase):
    def test_second_schedule(self):
        for h in (6, 9, 30, 33):
            self.assertEqual(c.command("switch", 3600*h), 4825000 if h < 24 else 4800000)
        self.assertEqual(c.command("switch", 27*3600), c.command("quarter", 27*3600))
        self.assertLess(c.command("switch", 27*3600+c.DT), c.command("quarter", 27*3600+c.DT))

    def test_preserve_first_648_steps(self):
        def journal(steps, other):
            path = Mock()
            path.open.return_value = BytesIO(b"header\n" + b"step\n"*steps + other)
            return path
        def plans(n):
            return journal(648, b"change\n"), journal(n, b"same\n")
        self.assertEqual(c.check_prefix(plans(648))["first_difference_s"], 97350)
        with self.assertRaisesRegex(ValueError, "passé modifié"):
            c.check_prefix(plans(647))
        with self.assertRaisesRegex(ValueError, "absence de bifurcation"):
            c.check_prefix((journal(649, b""), journal(649, b"")))

    def test_choice_at_midnight(self):
        runs = dict(zip(c.REVISION, pair().values()))
        runs["quarter"]["hourly"][27]["supply_kg"] += 50
        runs["quarter"]["hourly"][33]["supply_kg"] -= 50
        result = c.decide(runs)["economics"]
        self.assertEqual(result["second_day_only"]["decision"], "switch")
        self.assertEqual(result["second_day_only"]["quarter_minus_variant_eur"], 1.)
        self.assertIsNone(result["constant"]["decision"])

    def test_hours(self):
        rows = trajectory()
        hours = c.hourly(rows)
        self.assertEqual([s["start_s"]//3600 for s in hours if s["premium"]],
                         [3, 4, 5, 6, 7, 8, 27, 28, 29, 30, 31, 32])
        self.assertTrue(all(h["fuel_kg"] == 3600 and h["supply_kg"] == 28800 for h in hours))
        rows[c.N]["t"] = c.DT
        with self.assertRaisesRegex(ValueError, "continue"):
            c.hourly(rows)

    def test_reset_at_midnight(self):
        rows = trajectory()
        rows[c.N-1]["step_error_kg"] = rows[c.N-1]["cumulative_error_kg"] = -2e-8
        with self.assertRaisesRegex(ValueError, "rupture du cumul"):
            c.hourly(rows)

    def test_unreconciled_hour(self):
        runs = pair()
        runs["hold"]["hourly"][27]["supply_kg"] += 1
        with self.assertRaisesRegex(ValueError, "supply_kg"):
            c.decide(runs)

    def test_repeated_day_missing_step(self):
        with self.assertRaises(ValueError):
            c.hourly(trajectory()[:-1])

    def test_newton_and_second_day(self):
        header = dict(trial="quarter", stamp=dict(boundaries_sha256=c.SCHEDULE["quarter"],
                      solver_options=dict(relative_tolerance=1e-12, continuity_tolerance=1e-12,
                                          step_control=dict(max_seconds=c.DT))),
                      gross_j_kg=c.ref.PCS, net_j_kg=c.ref.PCI,
                      schedule=dict(knots=[dict(time_s=h*3600, conditions=dict(regulation={
                          c.ref.VALVE: {c.ref.SETTING: 4825000 if h in (6, 9, 30, 33) else 4800000}
                      })) for h in c.HOURS]))
        c.program(header)
        solver = header["stamp"]["solver_options"]
        solver["relative_tolerance"] = 1e-8
        with self.assertRaisesRegex(ValueError, "Newton"):
            c.program(header)
        solver["relative_tolerance"] = 1e-12
        header["schedule"]["knots"][7]["conditions"]["regulation"][c.ref.VALVE][c.ref.SETTING] = 4800000
        with self.assertRaisesRegex(ValueError, "consigne"):
            c.program(header)

    def test_no_cancellation_between_clients(self):
        a = {k: [2.]*c.N for k in ("a", "b")}
        b = {k: series.copy() for k, series in a.items()}
        b["a"][0] += 1e-5
        b["b"][0] -= 1e-5
        with self.assertRaisesRegex(ValueError, "service au pas"):
            c.ref.check_service(a, b, c.DT)
        b = {k: [2.+1e-9]*c.N for k in a}
        with self.assertRaisesRegex(ValueError, "service horaire"):
            c.ref.check_service(a, b, c.DT)

    def test_second_day_defect(self):
        rows = trajectory()[c.N:]
        rows[-1]["cumulative_error_kg"] = -6e-8
        total = c.totals(rows, 10, 6e-8, c.D(0))
        with self.assertRaisesRegex(ValueError, "solver_balance_kg"):
            c.closure(total, 7*c.DAY)

    def test_pci_pcs_and_independent_defect(self):
        for key in ("balance_mwh_pcs", "drive_mwh_pci", "independent_defect_kg", "summed_errors_kg"):
            total = c.totals(trajectory(), 10, 0, c.D(0))
            c.closure(total, 7*c.END)
            total[key] += 0.001
            with self.assertRaises(ValueError, msg=key):
                c.closure(total, 7*c.END)

    def test_no_ranking(self):
        runs = pair()
        runs["quarter"]["day2"]["closing_kg"] -= 1e-10
        self.assertIsNone(c.decide(runs)["economics"])
        runs = pair()
        runs["hold"]["failures"].append("day1 / solver_balance_kg")
        self.assertIsNone(c.decide(runs)["economics"])

    def test_tariffs_and_tie(self):
        runs = pair()
        result = c.decide(runs)["economics"]
        self.assertTrue(all(r["decision"] is None for r in result.values()))
        self.assertEqual(result["constant"]["accounts"]["hold"]["net_eur"], 8*c.END*0.5)
        runs["quarter"]["hourly"][3]["supply_kg"] += 50
        runs["quarter"]["hourly"][9]["supply_kg"] -= 50
        result = c.decide(runs)["economics"]
        self.assertEqual(result["daily"]["hold_minus_variant_eur"], -1.)
        self.assertIsNone(result["second_day_only"]["decision"])


if __name__ == "__main__":
    unittest.main()
