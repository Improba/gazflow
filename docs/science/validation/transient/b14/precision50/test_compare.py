"""Contrôles de service, couverture et reprise historique de B14."""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import compare as audit


class PrecisionTest(unittest.TestCase):
    def test_linear_interpolation_and_speed(self):
        demand, speed, pressure = audit.schedule("peak", 21600)
        self.assertAlmostEqual(demand["exit02"], 52.499 * 1.03)
        self.assertAlmostEqual(60 * speed[audit.CS2], 5582.5)
        self.assertAlmostEqual(pressure, 6180000)
        control = audit.schedule("pressure", 21600)
        self.assertEqual(control[0], demand)
        self.assertEqual(control[2], pressure)
        self.assertAlmostEqual(60 * control[1][audit.CS2], 5500)
        a = audit.schedule("peak", 18000)
        middle = audit.schedule("peak", 19800)
        self.assertAlmostEqual(middle[2], (pressure + a[2]) / 2)
        self.assertEqual(audit.schedule("nominal", 21600)[2], 6e6)

    def test_service_changes_are_visible(self):
        demand, speed, pressure = audit.schedule("peak", 21600)
        point = dict(time_s=21600, injection_kg_s={k: -v for k, v in demand.items()},
                     speed_per_s={k: [v] for k, v in speed.items()},
                     pressure_pa=dict(entry01=pressure))
        self.assertEqual(audit.errors("peak", point), (0., 0., 0.))
        point["injection_kg_s"]["exit03"] += 1e-4
        point["speed_per_s"][audit.CS2][0] -= 0.1
        point["pressure_pa"]["entry01"] -= 2.
        for value, expected in zip(audit.errors("peak", point), (1e-4, .1, 2.)):
            self.assertAlmostEqual(value, expected)
        point["speed_per_s"][audit.CS2].clear()
        with self.assertRaises(ValueError):
            audit.errors("peak", point)

    def test_log_shape(self):
        with tempfile.TemporaryDirectory() as out:
            path = Path(out) / "journal"
            records = ["B14-PRECISION11 " + json.dumps(dict(case=k, arm=v))
                       for k, v in audit.KEYS]
            path.write_text("\n".join(records))
            self.assertEqual(list(audit.read(path)), audit.KEYS)
            with self.assertRaises(ValueError):
                audit.report(path, path)
            for batch in (records[1:], records + records[:1], list(reversed(records))):
                path.write_text("\n".join(batch))
                with self.assertRaises(ValueError):
                    audit.read(path)

    def test_archive(self):
        report = json.loads((audit.HERE / "resultats.json").read_text())
        protocol = (audit.HERE / "protocole.md").read_bytes()
        self.assertEqual(report["protocol_sha256"], hashlib.sha256(protocol).hexdigest())
        self.assertEqual(report["network_sha256"], audit.NETWORK)
        self.assertEqual(report["commands"], audit.COMMANDS)
        self.assertEqual(report["tolerances"], json.loads(json.dumps(audit.TOLERANCES)))
        self.assertEqual(set(report["cases"]), set(audit.COMMANDS))
        self.assertTrue(audit.matches_protocol(report))
        for case, pair in report["cases"].items():
            self.assertTrue(pair["historical_trace_match"])
            for arm in audit.TOLERANCES:
                row = pair[arm]
                self.assertEqual(row["steps"], 288)
                self.assertLessEqual(row["max_demand_error_kg_s"], 1e-6)
                self.assertLessEqual(row["max_speed_error_per_s"], 1e-6)
                self.assertLessEqual(row["max_anchor_error_pa"], 1)
                self.assertLessEqual(abs(row["signed_kg"]), 1e-7)
                self.assertRegex(row["trace_sha256"], "^[0-9a-f]{64}$")
                self.assertEqual(row["pressure_margin_pa"], min(v[0] for v in row["exit_minima"].values()))
                if case == "pressure":
                    self.assertEqual(set(row["failures"].values()), {17700.})
                    for margin, time in row["exit_minima"].values():
                        self.assertLess(margin, -1.)
                        self.assertEqual(time, 25500.)
                else:
                    self.assertGreater(row["pressure_margin_pa"], 0.)

    def test_decision_rejects_missing_refusal_and_new_limit(self):
        for case, edit in [
            ("pressure", dict(issues=[], failures={})),
            ("pressure", dict(issues=["pressions", "pompage"])),
            ("nominal", dict(complete=False)),
            ("peak", dict(issues=["pompage"])),
        ]:
            report = json.loads((audit.HERE / "resultats.json").read_text())
            report["cases"][case]["strict"].update(edit)
            self.assertFalse(audit.matches_protocol(report))


if __name__ == "__main__":
    unittest.main()
