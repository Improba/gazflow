from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest

from controler import (BASE, CUT, HOURS, LEVELS, P_REF, PEAK, PRICE, REFERENCE_PRICE, START, admissible,
                       clock, closure, command, judge, margin, pick, prior, rank, resolution_pa, resumed,
                       storage_law, without_later_keys)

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


RANKED = ("premium_eur_kg", "floor_eur", "nominal", "minimax", "extra_cost_eur", "worst_regret_eur")


def ranked(rows):
    """Champs du classement publiés avant comme après l'enjeu de clôture."""
    return [{k: row[k] for k in RANKED} for row in rows]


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

    def test_refused_plan_is_not_ranked(self):
        runs = dict(a=run(), b=run(supply=1., failures=["bilan"]), c=run(supply=1., closing=1e6 - 1.))
        self.assertEqual([*admissible(runs)], ["a", "c"])

    def test_closure_has_no_reference_plan(self):
        runs = dict(a=run(closing=1e6 + 1.), b=run(closing=1e6 - 2., reference=1e6 + 0.5),
                    c=run(closing=1e6))
        stake = closure(runs)
        self.assertEqual(stake["max_stock_gap_kg"], 3.)
        self.assertEqual(stake["stake_eur"], 3. * REFERENCE_PRICE)
        self.assertEqual(stake["max_reference_gap_kg"], 1.)
        self.assertEqual(closure(dict(reversed(runs.items()))), stake)

    def test_ranking_needs_the_closure_stake_under_the_margin(self):
        self.assertEqual(margin(dict(a=1., b=4., c=2.5)), 1.5)
        # Coûts séparés de 5 € (achats de 10 kg à 0,5 €/kg) ; enjeu 2,5 € puis 5 €.
        clear = rank(dict(a=run(100.), b=run(110., closing=1e6 + 5.)))
        self.assertTrue(all(r["decided"] and r["nominal"] == "a" for r in clear))
        self.assertEqual(clear[0]["stake_to_margin"], 0.5)
        tied = rank(dict(a=run(100.), b=run(110., closing=1e6 + 10.)))
        self.assertTrue(all(not r["decided"] and r["nominal"] is r["minimax"] is None for r in tied))
        self.assertEqual(REFERENCE_PRICE, PRICE)

    def test_tolerance_follows_the_newton_criterion(self):
        stamp = dict(solver_options=dict(relative_tolerance=2e-13))
        self.assertEqual(resolution_pa(stamp), 2e-13 * 8390000.)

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

    def test_realized_closure_can_prevent_confirmation_even_at_zero_regret(self):
        before = dict(rankings=rank(dict(garder=run(100.), decaler=run(90.))))
        after = dict(rankings=rank(dict(garder=run(100.), decaler=run(90., closing=1e6 + 10.))))
        for row in judge(before, after):
            self.assertEqual(row["decided"], dict(forecast=True, actual=False))
            self.assertEqual(row["regret_eur"], dict(nominal=0., minimax=0.))
            self.assertEqual(row["confirmed"], dict(nominal=False, minimax=False))

    def test_same_size_but_different_tariffs_cannot_be_compared(self):
        before = dict(rankings=rank(dict(garder=run(100.), decaler=run(90.))))
        after = dict(rankings=before["rankings"][::-1])
        with self.assertRaisesRegex(ValueError, "tarifs"):
            judge(before, after)

    def test_choice_rejected_on_realization_has_no_regret(self):
        before = dict(rankings=rank(dict(garder=run(100.), decaler=run(90.), retour=run(110.))))
        realized = dict(garder=run(100.), decaler=run(90., failures=["bilan"]), retour=run(110.))
        after = dict(rankings=rank(admissible(realized)))
        for row in judge(before, after):
            self.assertEqual(row["choice"], dict(nominal="decaler", minimax="decaler"))
            self.assertEqual(row["regret_eur"], dict(nominal=None, minimax=None))
            self.assertEqual(row["confirmed"], dict(nominal=False, minimax=False))

    def test_incompatible_storage_laws_cannot_be_compared(self):
        with self.assertRaisesRegex(ValueError, "stockage"):
            judge(RESULT["forecast"], ISOTHERMAL["actual"])

    def test_resume_comparison_requires_the_whole_original_grid(self):
        def journal(path, trial, offset, times, value=2):
            rows = [dict(event="initial", trial=trial, offset_s=offset)]
            rows.extend(dict(event="sample", time_s=t, x=value) for t in times)
            rows.append(dict(event="complete", steps=len(times)))
            path.write_text("".join(json.dumps(row, separators=(",", ":")) + "\n" for row in rows))

        _, times = prior.calendar(100)
        suffix = [t for t in times if t > START]
        self.assertEqual(len(suffix), 437)
        with tempfile.TemporaryDirectory() as folder:
            a, b = Path(folder, "a"), Path(folder, "b")
            journal(a, "actual_quarter", CUT, times)
            journal(b, "original", START, suffix)
            self.assertEqual(resumed(a, b), dict(steps=437, identical=True))
            journal(b, "original", START, suffix, value=2.0)
            self.assertFalse(resumed(a, b)["identical"])
            for incomplete in (suffix[-1:], suffix[:-1], [suffix[1], *suffix[1:]]):
                journal(b, "original", START, incomplete)
                with self.assertRaises(ValueError):
                    resumed(a, b)
            journal(b, "original", START, suffix)
            with b.open("a") as stream:
                stream.write("{}\n")
            with self.assertRaisesRegex(ValueError, "fin de reprise"):
                resumed(a, b)

    def test_published_result(self):
        self.assertEqual(RESULT["resume"], dict(steps=437, identical=True))
        for part in ("forecast", "actual"):
            published = RESULT[part]
            self.assertEqual(published["pipe_storage"], "thermal_relaxation")
            kept = admissible(published["runs"])
            self.assertEqual([*kept], published["admissible"])
            self.assertEqual(closure(kept), published["closure"])
            self.assertEqual(rank(kept), published["rankings"])
            for r in published["runs"].values():
                self.assertLessEqual(abs(r["independent_defect_kg"]), 1e-7)
                self.assertLessEqual(abs(r["reference_minus_nominal_kg"]), r["nominal_tolerance_kg"])
                self.assertAlmostEqual(r["closing_thermal_kg"] + r["reference_minus_nominal_kg"],
                                       r["closing_minus_nominal_kg"], places=6)
        self.assertEqual(judge(RESULT["forecast"], RESULT["actual"]), RESULT["verdict"])

    def test_isothermal_result_is_still_accepted(self):
        """Non-régression : le calcul isotherme publié passe le nouveau contrôle, mêmes montants."""
        for part in ("forecast", "actual"):
            runs = legacy(ISOTHERMAL[part]["runs"])
            kept = admissible(runs)
            self.assertEqual([*kept], ["garder", "retour", "decaler"])
            self.assertEqual(closure(kept)["stake_eur"], 0.)
            rows = rank(kept)
            self.assertTrue(all(r["decided"] for r in rows))
            self.assertEqual(ranked(rows), ISOTHERMAL[part]["rankings"])
        self.assertEqual(ranked(rank(admissible(legacy(ISOTHERMAL["actual"]["runs"])))),
                         ISOTHERMAL["actual"]["rankings"])
        old = judge(ISOTHERMAL["forecast"], ISOTHERMAL["actual"])
        for row in old:
            row.pop("decided")
        self.assertEqual(old, ISOTHERMAL["verdict"])


if __name__ == "__main__":
    unittest.main()
