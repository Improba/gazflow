"""Contrôles négatifs du tri stationnaire commun."""

import json
import unittest

from check_screen135 import parse, select


def candidate():
    return dict(ok=True, mode="compression", failures={}, limits=[], flow_kg_s=1.0,
                fuel_kg_s=0.06, machine={"shaft_power_w": 1e6, "machine_id": "compressor_2",
                "head_j_kg": 8e5, "mass_flow_kg_s": 1., "adiabatic_efficiency": .8},
                pressure_margin=["source_4/min_pa", [1.0, 0.0]])


class Screen(unittest.TestCase):
    def test_only_complete_cold_pair_can_be_selected(self):
        records = {(0, variant, mesh, False): candidate()
                   for variant in ("nominal", "outage") for mesh in (None, 2000)}
        self.assertEqual(select(records), 0)
        del records[(0, "outage", 2000, False)]
        records[(0, "outage", 2000, True)] = candidate()
        self.assertIsNone(select(records))
        for failure in ({"mode": "bypass"}, {"fuel_kg_s": 0.0}, {"flow_kg_s": -1},
                        {"limits": ["surge"]}, {"machine": {"shaft_power_w": 0}},
                        {"pressure_margin": ["source_4/min_pa", [-2.0, 0.0]]}):
            records[(0, "outage", 2000, False)] = dict(candidate(), **failure)
            self.assertIsNone(select(records))

    def test_pressure_campaign_has_its_own_labels_and_needs_both_regimes(self):
        rows = ["B14-PRESSURE " + json.dumps(dict(id=i, variant=variant, mesh_m=mesh,
                warm=False, report=candidate()))
                for i in range(11, 23) for variant in ("nominal", "outage")
                for mesh in (None, 2000)]
        records = parse(rows, pressure=True)
        self.assertEqual(select(records, pressure=True), 11)
        records[(11, "outage", 2000, False)] = {"error": "failed"}
        self.assertEqual(select(records, pressure=True), 12)
        with self.assertRaisesRegex(ValueError, "incomplet"):
            parse(rows, pressure=False)

    def test_synthetic_screen_cannot_pass_as_public(self):
        public, derived = "a" * 64, "b" * 64
        proof = f"test drive ... B14-ENERGY public={public} derived={derived}"
        rows = ["B14-DRIVE " + json.dumps(dict(id=i, variant=variant, mesh_m=mesh,
                warm=False, report=candidate(), network_sha256=derived))
                for i in range(11, 23) for variant in ("nominal", "outage")
                for mesh in (None, 2000)]
        self.assertEqual(select(parse([proof, *rows], drive=True), pressure=True), 11)
        with self.assertRaisesRegex(ValueError, "combustible"):
            parse([proof, rows[0].replace("0.06", "0.07"), *rows[1:]], drive=True)
        for altered in [rows, [proof, proof, *rows], [proof.replace(derived, public), *rows],
                        [proof, rows[0].replace(derived, public), *rows[1:]]]:
            with self.assertRaisesRegex(ValueError, "Empreinte"):
                parse(altered, drive=True)
        with self.assertRaisesRegex(ValueError, "incomplet"):
            parse([proof, *rows], pressure=True)

    def test_reader_requires_original_cases_and_unique_rows(self):
        rows = ["B14-SCREEN " + json.dumps(dict(id=i, variant=variant, mesh_m=None,
                warm=False, original=i == 10, report=candidate()))
                for i in range(11) for variant in ("nominal", "outage")]
        with self.assertRaisesRegex(ValueError, "Témoin"):
            parse(rows)
        with self.assertRaisesRegex(ValueError, "dupliqué"):
            parse(rows + rows[:1])


if __name__ == "__main__":
    unittest.main()
