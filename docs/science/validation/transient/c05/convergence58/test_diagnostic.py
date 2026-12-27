"""Témoins de maintien de pression et de couverture, sans corpus externe."""
import unittest
from pathlib import Path

from diagnostic import BOUNDARY, CLOSED, PRESSURES, case, inspect


def sample(t, pocket, downstream, mode=BOUNDARY):
    p = {f"p_{n}_pa": pocket for n in PRESSURES}
    p.update(p_1785_pa=downstream, q_40_kg_s=0., q_78_kg_s=0., integrator="tr_bdf2",
             stage_floor_s=1., mode_40=dict(element="regulator", mode=CLOSED),
             mode_78=dict(element="regulator", mode=mode))
    return dict(t_s=t, pocket=p)


def trace():
    return [sample(60, 5_500_000, 5_300_000), sample(120, 5_499_000, 5_299_000),
            sample(86400, 5_499_000, 5_301_000, CLOSED)]


class Pocket(unittest.TestCase):
    def test_grid_names_are_the_bank_keys(self):
        self.assertEqual(str(case(Path("j1590-300-isothermal.json"))[1]), "300")
        self.assertEqual(case(Path("j2476-37.5-thermal_relaxation.json")),
                         ("2476", 37.5, "thermal_relaxation"))
        with self.assertRaises(ValueError):
            case(Path("j1590-200-isothermal.json"))

    def test_isolation_in_an_observed_interval(self):
        result = inspect(5_500_000, trace())
        self.assertTrue(result["endpoint_checks_pass"])
        self.assertEqual(result["transitions_40_78"],
                         [dict(interval_s=[120, 86400], before=["closed", "boundary"],
                               after=["closed", "closed"])])

    def test_peak_after_closure(self):
        steps = trace()
        steps[-1] = sample(86400, 5_499_070, 5_301_000, CLOSED)
        result = inspect(5_500_000, steps)
        self.assertFalse(result["endpoint_checks_pass"])
        self.assertEqual(result["max_above_envelope_pa"], 70)
        self.assertEqual(result["rise_interval_s"], [120, 86400])

    def test_hidden_trapezoid_minimum_is_possible(self):
        steps = trace()
        steps[-1] = sample(86400, 5_498_999, 5_301_000, CLOSED)
        self.assertTrue(inspect(5_500_000, steps)["endpoint_checks_pass"])
        steps[-1]["pocket"]["integrator"] = "implicit_euler"
        result = inspect(5_500_000, steps)
        self.assertFalse(result["endpoint_checks_pass"])
        self.assertEqual(result["max_euler_error_pa"], 1)

    def test_inconsistent_closing_boundary(self):
        steps = trace()
        steps[-1]["pocket"]["mode_78"]["mode"] = BOUNDARY
        result = inspect(5_500_000, steps)
        self.assertFalse(result["endpoint_checks_pass"])
        self.assertEqual(result["max_boundary_error_pa"], 2000)

    def test_other_outlet_can_bind(self):
        steps = trace()
        steps[0]["pocket"]["p_987_pa"] = 5_299_998
        self.assertEqual(inspect(5_500_000, steps)["max_above_envelope_pa"], 2)

    def test_uncovered_or_inconsistent(self):
        for change in (lambda s: s.clear(), lambda s: s[1].update(t_s=s[0]["t_s"]),
                       lambda s: s[0]["pocket"].update(p_3133_pa=float("nan")),
                       lambda s: s[0]["pocket"]["mode_78"].update(mode="forced_closed"),
                       lambda s: s[0].update(p={"innode_4": 42})):
            steps = trace()
            change(steps)
            with self.assertRaises(ValueError):
                inspect(5_500_000, steps)
        self.assertFalse(inspect(5_500_000, trace()[:-1])["endpoint_checks_pass"])
        steps = trace()
        steps[0]["pocket"]["q_40_kg_s"] = 1e-6
        self.assertFalse(inspect(5_500_000, steps)["endpoint_checks_pass"])


if __name__ == "__main__":
    unittest.main()
