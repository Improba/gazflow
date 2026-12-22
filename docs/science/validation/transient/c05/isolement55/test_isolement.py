"""Contrôles rapides, sans données GasLib ni nouvelle simulation."""
from copy import deepcopy
import unittest

from controler import CODES, verdict
from isoler import HERE, POCKET, REGULATORS, STATION, isolate, read


def fixture():
    commands = dict(closed_regulators=["controlValve_1"], stopped_stations=[], targets_pa={},
                    external_references_pa={"innode_2823": 6.9e6}, closed_elements=["valve_1"])
    flows = {**dict.fromkeys((*REGULATORS, STATION), 0.), "controlValve_80": 3.}
    return commands, dict(flow=flows, p={POCKET: 1.4e6})


class IsolationTests(unittest.TestCase):
    def test_only_idle_elements_change(self):
        commands, result = fixture()
        before = deepcopy(commands)
        c = isolate(commands, result)
        self.assertEqual(commands, before)
        self.assertEqual(set(c["closed_regulators"]) - set(before["closed_regulators"]), set(REGULATORS))
        self.assertEqual(c["stopped_stations"], [STATION])
        self.assertEqual(c["external_references_pa"], {"innode_2823": 6.9e6, POCKET: 1.4e6})
        for key in ("closed_elements", "targets_pa"):
            self.assertEqual(c[key], before[key])

    def test_refuse_an_element_in_use(self):
        for key in (*REGULATORS, STATION):
            commands, result = fixture()
            result["flow"][key] = 1e-9
            with self.assertRaisesRegex(ValueError, key):
                isolate(commands, result)

    def test_refuse_a_regulator_with_a_setpoint(self):
        commands, result = fixture()
        commands["targets_pa"]["controlValve_13"] = 5e6
        with self.assertRaisesRegex(ValueError, "commandé"):
            isolate(commands, result)

    def test_programs_only_change_the_last_pressure(self):
        for code in CODES:
            old = read(HERE.parent / f"secteurs54/{code}act.json")
            new = read(HERE / f"{code}act.json")
            self.assertEqual(old[:-1], new[:-1])
            self.assertEqual(old[-1]["delta_kg_s"], new[-1]["delta_kg_s"])
            self.assertLess(abs(new[-1]["delta_pa"] - old[-1]["delta_pa"]), 1e4)

    def test_published_days_pass_every_criterion(self):
        report = read(HERE / "resultats.json")
        self.assertEqual(set(report), set(CODES))
        for item in report.values():
            day = item["day"]
            self.assertTrue(all(item["verdict"].values()))
            self.assertEqual(item["verdict"], verdict(day))
            self.assertEqual(day["flow_excursions"], {})
            self.assertLess(abs(day["stock_change_kg"]), 1e-4)


if __name__ == "__main__":
    unittest.main()
