"""Contrôles négatifs du lecteur de la seule copie synthétique."""
from copy import deepcopy
import json
from pathlib import Path
import tempfile
import unittest

from check_active_day import compare
from check_drive135_days import CS, DERIVED, MARK, PUBLIC, check_ledger, check_point, identity, read


def initial():
    demand = .4 * 40000 * .785 / 3600
    q = 40 - demand
    shaft = q * 24000 / .8
    fuel = 3 * shaft / 50e6
    return dict(time_s=0, stock_kg=1e6, boundary_kg=0., residual_kg=0.,
                sources_kg_s=[28.6, 49.6, 28., 40 + fuel, 79.6, 119.6],
                sink_count=99, sink_range_kg_s=[demand, demand], sink71_kg_s=demand,
                pipe125_in_kg_s=-40-fuel, source_4_pa=5e6,
                mode="compression", equation="setpoint", fuel_node=None,
                flow_kg_s=q, fuel_kg_s=fuel,
                machine=dict(machine_id="compressor_2", mass_flow_kg_s=q,
                             shaft_power_w=shaft, head_j_kg=24000.,
                             adiabatic_efficiency=.8, outlet_pressure_pa_abs=6.1e6),
                drive=dict(drive_id="drive_2", net_calorific_value_j_kg=50e6,
                           shaft_power_w=shaft, input_power_w=3*shaft, fuel_kg_s=fuel))


def refused():
    return dict(campaign=MARK, size=135, variant="nominal", candidate_id="synthetic-CS2-11",
                active=[CS], public_sha256=PUBLIC, network_sha256=DERIVED,
                drive_2_coefficients=[0., 3., 0.], mesh_m=2000., plan_sha256="b"*64,
                error="test de refus", ledger=[])


class DerivedDays(unittest.TestCase):
    def test_derivation_is_mandatory_even_on_refusal(self):
        row = refused()
        identity(row)
        for key, wrong in [("network_sha256", PUBLIC), ("public_sha256", DERIVED),
                           ("drive_2_coefficients", [.01, 0., 0.]), ("campaign", "B14-BIS"),
                           ("candidate_id", "135-11"), ("mesh_m", 3000)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                identity(dict(row, **{key: wrong}))

    def test_rejects_mixed_duplicate_or_unequal_logs(self):
        row = refused()
        line = MARK + " " + json.dumps(row) + "\n"
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "fixture.log"
            path.write_text(line, encoding="utf-8")
            self.assertEqual(read(path, ("nominal",)), [row])
            for text in [line*2, line + 'B14-BIS {}\n', line.replace(MARK, "B14")]:
                path.write_text(text, encoding="utf-8")
                with self.assertRaises(ValueError):
                    read(path, ("nominal",))
        with self.assertRaises(ValueError):
            compare([row], [dict(row, error="autre refus")])

    def test_independent_flow_stock_and_drive_checks(self):
        p = initial()
        check_point(p, "nominal", 1e6)
        for key, wrong in [("sink_count", 98), ("sink71_kg_s", 3.),
                           ("fuel_node", "elsewhere"), ("fuel_kg_s", 0.),
                           ("boundary_kg", .001), ("stock_kg", 1e6+.001),
                           ("pipe125_in_kg_s", 40.), ("source_4_pa", 5e6+2)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                check_point(dict(p, **{key: wrong}), "nominal", 1e6)
        for key in ["shaft_power_w", "input_power_w"]:
            wrong = deepcopy(p)
            wrong["drive"][key] *= .99
            with self.assertRaises(ValueError):
                check_point(wrong, "nominal", 1e6)
        with self.assertRaises(ValueError):
            check_point(p, "outage", 1e6)
        p["sources_kg_s"][1] = 0.
        p["sources_kg_s"][4] = 129.2
        check_point(p, "outage", 1e6)
        with self.assertRaises(ValueError):
            check_ledger(dict(balance={"accepted_steps": 1}, ledger=[p]), p)


if __name__ == "__main__":
    unittest.main()
