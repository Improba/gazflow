from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest

from controler import (BASE, HOURS, LEVELS, P_REF, PEAK, PRICE, START, admissible, clock, command,
                       judge, pair_tolerance, pick, rank, resolution_pa, resumed, storage_law,
                       without_later_keys)

HERE = Path(__file__).resolve().parent
RESULT = json.loads((HERE / "resultats.json").read_text())
# Calcul isotherme publié le 23 décembre 2026, conservé pour la non-régression.
ISOTHERMAL = json.loads((HERE / "resultats-isotherme-2026-12-23.json").read_text())


def run(supply=100., premium=10., closing=1e6, reference=None, slope=6., failures=()):
    return dict(supply_kg=supply, change_kg=0., premium_supply_kg=premium, closing_kg=closing,
                closing_reference_kg=closing if reference is None else reference,
                reference_slope_kg_pa=slope, pressure_resolution_pa=2e-13 * P_REF,
                failures=[*failures])


def legacy(runs):
    """Programmes publiés avant le 25 décembre 2026 : isothermes, sans pente publiée."""
    return {k: dict(r, closing_reference_kg=r["closing_kg"], reference_slope_kg_pa=None,
                    pressure_resolution_pa=None) for k, r in deepcopy(runs).items()}


def replayed(part):
    """Rejouer l'admission sur les programmes publiés, sans les refus qu'elle a ajoutés."""
    runs = deepcopy(part["runs"])
    for r in runs.values():
        r["failures"] = [f for f in r["failures"] if f != "stock final différent"]
    return runs


class Morning(unittest.TestCase):
    def test_commands(self):
        for plan in HOURS:
            self.assertEqual(command(plan, "annoncee")(None, START, None)[0::2], (PEAK, -3.75))
            self.assertEqual(command(plan, "annoncee")(None, START + 64800, None)[0::2], (BASE, 0.))
            self.assertEqual(len(HOURS[plan]), len(LEVELS[plan]))
        self.assertEqual(command("retour", "annoncee")(None, START + 5400, None)[0], (PEAK + BASE)/2)
        self.assertEqual(command("decaler", "annoncee")(None, START + 21600, None)[0], PEAK)
        self.assertEqual(command("garder", "realisee")(None, START + 10800, None)[2], 5.5)

    def test_clock_reaches_every_hour_and_midnight(self):
        for demand in ("annoncee", "realisee"):
            times = clock(demand)
            self.assertEqual(times, sorted(set(times)))
            self.assertTrue(set(range(3600, 64801, 3600)) <= set(times))
            self.assertEqual(times[-1], 64800)

    def test_no_winner_under_the_floor(self):
        self.assertIsNone(pick(dict(a=1., b=1. + 1e-5), 1e-4))
        self.assertEqual(pick(dict(a=1., b=1.1), 1e-4), "a")

    def test_refused_or_drained_plan_is_not_ranked(self):
        runs = dict(a=run(), b=run(supply=1., failures=["bilan"]),
                    c=run(supply=1., closing=1e6 - 1., reference=1e6 - 1e-3))
        self.assertEqual([*admissible(runs)], ["a"])
        self.assertEqual(runs["c"]["failures"], ["stock final différent"])
        self.assertEqual(runs["c"]["stock_gap_value_eur"], -PRICE)

    def test_closing_compares_the_stock_at_reference_temperature(self):
        """Un écart thermique de S ne compte pas, un écart de S0 au-delà de la résolution oui."""
        tolerance = 2 * 6. * 2e-13 * P_REF
        runs = dict(a=run(), b=run(supply=1., closing=1e6 - 3., reference=1e6 - 0.9*tolerance),
                    c=run(supply=1., closing=1e6, reference=1e6 + 1.1*tolerance))
        self.assertEqual([*admissible(runs)], ["a", "b"])
        self.assertAlmostEqual(runs["b"]["reference_gap_tolerance_kg"], tolerance)

    def test_tolerance_follows_the_newton_criterion(self):
        stamp = dict(solver_options=dict(relative_tolerance=2e-13))
        self.assertEqual(resolution_pa(stamp), 2e-13 * 8390000.)
        self.assertEqual(pair_tolerance(run(slope=5.), run(slope=7.)), 12. * 2e-13 * P_REF)
        # Sans pente publiée (journal isotherme antérieur), l'égalité exacte est exigée.
        self.assertEqual(pair_tolerance(legacy(dict(a=run()))["a"], run()), 0.)

    def test_storage_law_is_read_then_set_aside_for_the_archived_steady_stamp(self):
        stamp = dict(model_options=dict(eos="gerg2008", pipe_storage="thermal_relaxation"),
                     solver_options=dict(relative_tolerance=1e-8, composition_coupling="predicted"))
        self.assertEqual(storage_law(stamp), "thermal_relaxation")
        self.assertEqual(without_later_keys(stamp), dict(model_options=dict(eos="gerg2008"),
                                                         solver_options=dict(relative_tolerance=1e-8)))
        self.assertEqual(storage_law(without_later_keys(stamp)), "isothermal")
        stamp["model_options"]["pipe_storage"] = "isentropic"
        with self.assertRaises(ValueError):
            storage_law(stamp)

    def test_wrong_choice_is_reported(self):
        before = dict(rankings=rank(dict(garder=run(100.), decaler=run(90.))))
        after = dict(rankings=rank(dict(garder=run(90.), decaler=run(100.))))
        for row in judge(before, after):
            self.assertEqual(row["choice"]["nominal"], "decaler")
            self.assertAlmostEqual(row["regret_eur"]["nominal"], 5.)
            self.assertFalse(row["confirmed"]["nominal"])

    def test_resume_comparison_is_exact(self):
        with tempfile.TemporaryDirectory() as folder:
            a, b = Path(folder, "a"), Path(folder, "b")
            a.write_text('{"event":"sample","x":1}\n{"event":"sample","x":2}\n')
            b.write_text('{"event":"initial"}\n{"event":"sample","x":2}\n')
            self.assertTrue(resumed(a, b)["identical"])
            b.write_text('{"event":"sample","x":2.0}\n')
            self.assertFalse(resumed(a, b)["identical"])

    def test_published_result(self):
        self.assertEqual(RESULT["resume"], dict(steps=437, identical=True))
        for part in ("forecast", "actual"):
            published = RESULT[part]
            self.assertEqual(published["pipe_storage"], "thermal_relaxation")
            runs = replayed(published)
            kept = admissible(runs)
            self.assertEqual(runs, published["runs"])
            self.assertEqual([*kept], published["admissible"])
            self.assertEqual(rank(kept) if len(kept) > 1 else None, published["rankings"])
            for r in published["runs"].values():
                self.assertLessEqual(abs(r["independent_defect_kg"]), 1e-7)
                self.assertNotIn("stock final sous le stock nominal", r["failures"])
                self.assertLessEqual(abs(r["reference_minus_nominal_kg"]), r["nominal_tolerance_kg"])
                self.assertAlmostEqual(r["closing_thermal_kg"] + r["reference_minus_nominal_kg"],
                                       r["closing_minus_nominal_kg"], places=6)
        both = RESULT["forecast"]["rankings"] and RESULT["actual"]["rankings"]
        self.assertEqual(judge(RESULT["forecast"], RESULT["actual"]) if both else None, RESULT["verdict"])

    def test_isothermal_result_is_still_accepted(self):
        """Non-régression : le calcul isotherme publié passe le nouveau contrôle tel quel."""
        for part in ("forecast", "actual"):
            runs = legacy(ISOTHERMAL[part]["runs"])
            kept = admissible(runs)
            self.assertEqual([*kept], ["garder", "retour", "decaler"])
            self.assertTrue(all(r["reference_gap_kg"] == 0. for r in runs.values()))
            self.assertEqual(rank(kept), ISOTHERMAL[part]["rankings"])
        self.assertEqual(judge(ISOTHERMAL["forecast"], ISOTHERMAL["actual"]), ISOTHERMAL["verdict"])


if __name__ == "__main__":
    unittest.main()
