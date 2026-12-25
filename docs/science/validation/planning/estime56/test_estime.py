from copy import deepcopy
import json
from pathlib import Path
import unittest

from controler import (MIDNIGHT_PA, MIDNIGHT_SHA, READINGS, TRUTH, check_tracking, matin,
                       state_error)

HERE = Path(__file__).resolve().parent
RESULT = json.loads((HERE / "resultats.json").read_text())
# Calcul isotherme publié le 23 décembre 2026, conservé pour la non-régression.
ISOTHERMAL = json.loads((HERE / "resultats-isotherme-2026-12-23.json").read_text())
MATIN = json.loads((matin.HERE / "resultats.json").read_text())
MATIN_ISOTHERMAL = json.loads((matin.HERE / "resultats-isotherme-2026-12-23.json").read_text())


class Estimate(unittest.TestCase):
    def test_state_error_is_signed_and_located(self):
        truth = dict(linepack_kg=10., p=dict(a=5., b=7.))
        self.assertEqual(state_error(dict(linepack_kg=8., p=dict(a=6., b=4.)), truth),
                         dict(linepack_kg=-2., largest_pressure_pa=-3., node="b"))
        self.assertEqual(state_error(dict(linepack_kg=8., p=dict(a=6., b=4.)), truth, (9., 10.5))
                         ["reference_linepack_kg"], -1.5)

    def test_another_midnight_state_is_refused(self):
        for law, digest in MIDNIGHT_SHA.items():
            header = dict(event="initial", trial="suivi", offset_s=matin.CUT, archive_sha256=digest)
            with self.assertRaises(ValueError):
                check_tracking(header, READINGS["compte"], b"autre", law)

    def test_readings_never_equal_the_truth(self):
        for readings in READINGS.values():
            self.assertTrue(all(a != b for a, b in zip(readings, TRUTH, strict=True)))
        self.assertNotEqual(MIDNIGHT_PA, 4790250.)

    def test_published_choice(self):
        error = {k: abs(r["state_error"]["linepack_kg"]) for k, r in RESULT.items()}
        self.assertLess(20*error["compte"], error["aveugle"])
        for case in RESULT.values():
            forecast = case["forecast"]
            self.assertEqual(forecast["pipe_storage"], "thermal_relaxation")
            kept = matin.admissible(forecast["runs"])
            self.assertEqual([*kept], forecast["admissible"])
            self.assertEqual(matin.closure(kept), forecast["closure"])
            self.assertEqual(matin.rank(kept), forecast["rankings"])
            both = forecast["rankings"] and MATIN["actual"]["rankings"]
            self.assertEqual(case["verdict"], matin.judge(forecast, MATIN["actual"]) if both else None)

    def test_isothermal_choice_is_still_accepted(self):
        """Non-régression : le calcul isotherme publié passe le nouveau contrôle, mêmes montants."""
        fields = ("premium_eur_kg", "floor_eur", "nominal", "minimax", "extra_cost_eur", "worst_regret_eur")
        for case in ISOTHERMAL.values():
            runs = {k: dict(r, closing_reference_kg=r["closing_kg"], reference_slope_kg_pa=None,
                            pressure_resolution_pa=None)
                    for k, r in deepcopy(case["forecast"]["runs"]).items()}
            kept = matin.admissible(runs)
            self.assertEqual([*kept], ["garder", "retour", "decaler"])
            rows = matin.rank(kept)
            self.assertTrue(all(r["decided"] for r in rows))
            self.assertEqual([{k: r[k] for k in fields} for r in rows], case["forecast"]["rankings"])
            verdict = matin.judge(case["forecast"], MATIN_ISOTHERMAL["actual"])
            for row in verdict:
                row.pop("decided")
            self.assertEqual(case["verdict"], verdict)
            for row in case["verdict"]:
                self.assertEqual(row["choice"], dict(nominal="decaler", minimax="decaler"))
                self.assertEqual(row["confirmed"], dict(nominal=True, minimax=True))


if __name__ == "__main__":
    unittest.main()
