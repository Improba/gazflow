"""Contrôles construits du recalage à pression terminale, sans corpus externe."""
from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import piloter
from reglage import BASE, HERE, actions, baseline, initial_guess, original, ref
from piloter import prefix


class Regulation(unittest.TestCase):
    def test_only_final_pressure_changes(self):
        for code in ref.CODES:
            for law in ref.LAWS:
                old = original(code)
                x = initial_guess(code, baseline(code, law)["stock_change_kg"])
                self.assertTrue(old[-1]["delta_pa"] < x < 0)
                self.assertLess(baseline(code, law)["stock_change_kg"], -1)
                new = actions(code, x)
                new[-1]["delta_pa"] = old[-1]["delta_pa"]
                self.assertEqual(new, old)
                for bad in (old[-2]["delta_pa"] - 1, 0.1, float("nan")):
                    with self.assertRaises(ValueError):
                        actions(code, bad)

    def test_secant(self):
        for kg in (-2, 0, 5):
            self.assertEqual(piloter.secant((-5, -4), (-3 + kg/2, kg)), -3)
        for end in ((1, 0), (1, -2), (0, 1), (1, float("nan"))):
            with self.assertRaises(ValueError):
                piloter.secant((0, 0), end)

    def test_preserve_old_action_file(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "1-act.json"
            from reglage import write_once
            write_once(path, {"a": 1})
            write_once(path, {"a": 1})
            path.write_text("[]")
            with self.assertRaises(ValueError):
                write_once(path, {"a": 1})
            self.assertEqual(path.read_text(), "[]")


class Integrity(unittest.TestCase):
    def test_strict_gates(self):
        row = dict(flow_violations=0, samples_outside_flow=0, hourly_outside=0,
                   recomputed_over_1e_7=0, stock_change_kg=-0.99999, elapsed_s=299.99)
        self.assertTrue(all(piloter.gates(True, row).values()))
        for kg in (-1, 1):
            gates = piloter.gates(True, dict(row, stock_change_kg=kg, elapsed_s=300))
            self.assertEqual(gates, dict(limits_and_mass=True, inventory_within_1kg=False,
                                         under_300_s=False))
        self.assertFalse(piloter.gates(False, row)["limits_and_mass"])
        for key in ("flow_violations", "samples_outside_flow", "hourly_outside",
                    "recomputed_over_1e_7"):
            self.assertFalse(piloter.gates(True, dict(row, **{key: 1}))["limits_and_mass"])

    def test_forbid_changes_before_23h_or_other_controls(self):
        code, law = "2476", "isothermal"
        program = actions(code, initial_guess(code, baseline(code, law)["stock_change_kg"]))
        stamp = dict(eos_evaluation="direct", model_options=ref.MANIFEST["model"],
                     boundaries_sha256=ref.MANIFEST[code]["boundaries"])
        day = dict(initial_mass_kg=10, actions=program, schedule_sha256="b"*64,
                   solver=ref.MANIFEST["solver"], steps=[dict(t_s=82800, p=4), dict(t_s=86400, p=5)])
        doc = dict(nomination=ref.MANIFEST[code]["nomination"], adjustments=[], stamp=stamp,
                   conditions={}, result={}, bounds_density_kg_m3=2, temperature_k=300,
                   nominated_reference_kg_s=4, day=day)
        changed = deepcopy(day)
        changed["steps"][-1].update(p=7)
        self.assertEqual(prefix(changed), prefix(day))
        changed["steps"][0].update(p=4.01)
        self.assertNotEqual(prefix(changed), prefix(day))
        start = ref.fingerprint([{}, {}, 2, 300, 4, 10])
        with patch.dict(BASE[code], initial_sha256=start):
            self.assertEqual(piloter.validate(doc, code, law, program), start)
            for alter in (
                    lambda d: d["day"].update(shooting={}),
                    lambda d: d["day"]["actions"][-1]["delta_kg_s"].update(source_7=1),
                    lambda d: d["day"]["actions"][22].update(delta_pa=0),
                    lambda d: d["day"].update(schedule_sha256=ref.MANIFEST[code]["schedule"]),
                    lambda d: d.update(adjustments=[{}]),
                    lambda d: d["stamp"]["model_options"].update(pipe_storage="thermal_relaxation"),
                    lambda d: d["day"]["solver"]["step_control"].update(max_seconds=150),
                    lambda d: d["day"].update(initial_mass_kg=11),
                    lambda d: d.update(result={"p": {}})):
                with self.subTest(alter=alter):
                    changed = deepcopy(doc)
                    alter(changed)
                    with self.assertRaises(ValueError):
                        piloter.validate(changed, code, law, changed["day"]["actions"])


class Search(unittest.TestCase):
    def test_full_replay_no_shooting_and_offline_review(self):
        code, law = "1590", ref.LAWS[1]
        binary = HERE / "piloter.py"
        calls = []

        def simulate(args, check, env):
            self.assertTrue(check)
            self.assertEqual((env["STOCKAGE"], env["PAS_MAX"]), (law, "300"))
            self.assertEqual(args[6:8], ["-", "jour-strict"])
            self.assertEqual(len(args), 9)
            calls.append(json.loads(args[8].read_text()))
            args[5].write_text(json.dumps({"day": {"report": {}, "kg": [1, -0.3][len(calls)-1]}}))

        def inspect(archive, network, doc, n, storage, program):
            kg = doc["day"]["kg"]
            return dict(stock_change_kg=kg, prefix_sha256="prefix", gates=dict(limits_and_mass=True,
                        inventory_within_1kg=abs(kg) < 1, under_300_s=False))

        witness = dict(baseline(code, law), prefix_sha256="prefix")
        with tempfile.TemporaryDirectory() as temp, patch.object(ref, "inputs"), patch.object(
                piloter, "fixed", return_value=witness), patch.object(ref.prior, "load"), patch.object(piloter, "audit", side_effect=inspect), patch.object(
                piloter.subprocess, "run", side_effect=simulate):
            args = Path(temp), Path(temp), Path(temp), code, law
            folder = Path(temp) / "temoins"
            folder.mkdir()
            provenance = dict(binary=ref.digest(binary), manifest=ref.digest(ref.HERE / "entrees.json"),
                              rayon=piloter.os.getenv("RAYON_NUM_THREADS"), omp=piloter.os.getenv("OMP_NUM_THREADS"))
            (folder / "lanceur.json").write_text(json.dumps(provenance))
            with self.assertRaisesRegex(ValueError, "moteur"):
                piloter.campaign(*args, HERE / "reglage.py")
            result = piloter.campaign(*args, binary)
            self.assertEqual(result, piloter.campaign(*args))
            with patch.dict(witness, prefix_sha256="changed"):
                with self.assertRaisesRegex(ValueError, "trajectoire"):
                    piloter.campaign(*args)
            with patch.dict(witness, sha256="changed"):
                with self.assertRaisesRegex(ValueError, "provenance"):
                    piloter.campaign(*args)
            self.assertEqual(len(calls), 2)
            self.assertLess(calls[1][-1]["delta_pa"], calls[0][-1]["delta_pa"])
            self.assertTrue(result["restored"])
            self.assertFalse(result["trials"][-1]["gates"]["under_300_s"])
            (Path(temp) / f"{code}-{law}/2-act.json").write_text("[]")
            with self.assertRaises(ValueError):
                piloter.campaign(*args)


if __name__ == "__main__":
    unittest.main()
