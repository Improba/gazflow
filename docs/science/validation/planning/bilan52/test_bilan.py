"""Vérifier les résultats publiés et la comparaison sans données externes."""
import json
from math import fsum
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from comparer import comparer

HERE = Path(__file__).resolve().parent


class Bilan(unittest.TestCase):
    def test_comparaison_sensible_aux_etats_et_a_la_grille(self):
        rows = [
            {"event": "initial", "offset_s": 86400, "elapsed_s": 1},
            {"event": "sample", "integrator": "implicit_euler", "time_s": 172800,
             "injections": {"a": 1, "b": -1}, "station": {"fuel_kg_s": 0.},
             "p": {"a": 100000}, "net_kg": 0., "step_error_kg": 0., "cumulative_error_kg": 0.},
            {"event": "complete", "steps": 1, "rejected": 0, "runtime_s": 0.5, "peak_kib": 100},
        ]
        with TemporaryDirectory() as d:
            old, new = Path(d)/"old", Path(d)/"new"

            def write(path):
                path.write_text("".join(json.dumps(row)+"\n" for row in rows))

            write(old)
            rows[1].update(net_kg=1.e-12, step_error_kg=-1.e-12, cumulative_error_kg=-1.e-12)
            write(new)
            self.assertEqual(list(map(float, comparer(old, new)["exchange_error"])), [0., 1.e-12])
            for key, value in (("p", {"a": 100001}), ("time_s", 172799)):
                before = rows[1][key]
                rows[1][key] = value
                write(new)
                with self.assertRaises(AssertionError):
                    comparer(old, new)
                rows[1][key] = before
            write(new)
            with new.open("a") as out:
                out.write(json.dumps(rows[-1]) + "\n")
            with self.assertRaises(AssertionError):
                comparer(old, new)

    def test_grand_reseau(self):
        control = json.loads((HERE/"grand_reseau.json").read_bytes())
        path = HERE.parents[1]/"transient/c05/nomination50/precision.json"
        reference = json.loads(path.read_bytes())["adjusted"]
        for key, value in control["avant"].items():
            self.assertEqual(value, reference[key])
        latest = control["apres"]
        for key in ("observed_steps", "rejected", "steps_outside_pressure", "stock_change_kg",
                    "original_high_nodes", "original_below_minimum_1"):
            self.assertEqual(latest[key], reference[key])
        self.assertTrue(latest["study_pass"])
        self.assertLess(latest["recomputed_max_balance_kg"], 1e-7)
        self.assertLess(abs(latest["final_balance_kg"]), 1e-7)

    def test_trajectoires_et_seuil(self):
        parts = json.loads((HERE/"decomposition.json").read_bytes())
        replay = json.loads((HERE/"comparaison.json").read_bytes())
        self.assertEqual(len(replay), 4)
        self.assertEqual(len(parts), 4)
        for case, source in (("a", "rapport"), ("b", "diagnostic")):
            prior = json.loads((HERE.parent/"replan50"/(source+".json")).read_bytes())
            for plan in ("actual_hold", "actual_quarter"):
                row = replay[f"{case}/{plan}.jsonl"]
                data = parts[f"{case.upper()}_{plan}"]
                self.assertEqual(row["samples_sha256"][0], prior["executions"][plan]["samples_sha256"])
                self.assertEqual(row["samples_sha256"][0], data["empreinte"])
                self.assertNotEqual(*row["samples_sha256"])
                self.assertEqual(row["rejected"], 0 if case == "a" else 2)
                self.assertEqual(row["steps"], 576 + row["rejected"])
                self.assertEqual(len(data["transitions"]), row["rejected"])
                errors = row["abs_sum_exchange_error"]
                self.assertLess(errors[1], errors[0])
                historical, actual = row["solver_defect"]
                self.assertEqual(historical, data["defaut_solveur_kg"])
                self.assertEqual(abs(historical) > 1e-7, case == "b" and plan == "actual_hold")
                self.assertLess(abs(actual), 1e-7)
                self.assertLess(abs(row["cumulative_day"][1]), 1e-7)
                self.assertEqual(len(data["par_conduite_kg"]), 278)
                self.assertAlmostEqual(fsum(data["par_conduite_kg"].values()) + data["defaut_aux_noeuds_kg"],
                                       data["defaut_geometrique_kg"], delta=1e-20)
                self.assertAlmostEqual(fsum(data["par_heure_de_fin_kg"].values()), historical, delta=1e-20)


if __name__ == "__main__":
    unittest.main()
