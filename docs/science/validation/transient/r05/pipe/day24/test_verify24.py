"""Small algebraic witnesses. No GazFlow run and no exported result required."""
import math
import unittest

from characteristics import C, K, L, S, advance, first_echo, total_mass
from verify24 import audit, balances, check_profile, check_restart


class DayWitness(unittest.TestCase):
    def test_equal_totals_do_not_guarantee_continuous_service(self):
        self.assertEqual(5400*2 + 81000*5.2, 432000)
        self.assertAlmostEqual(first_echo(5.2, 1.15/K), -2.48120708, places=7)
        self.assertGreater(first_echo(8., 1.15/K), 99.)
        self.assertAlmostEqual(1/K, 2*L/C)
        self.assertEqual([total_mass(t) for t in (0,5400,10800,86400)], [27000,10800,27000,27000])
        self.assertLess(3*math.sqrt(L/(3*C*C*S)/.003), 36.52)

    def test_first_restart_satisfies_both_discrete_equations(self):
        for n, dt, p0, q0 in [(4,300,1170145.530158,5.996765996494),
                              (8,150,1125292.650917,5.986993292575),
                              (16,75,1103072.461014,5.949114576516)]:
            old = [(1080000.,4+j/n) for j in range(n+1)]
            state = advance(old, dt, 8.)
            self.assertAlmostEqual(state[0][0], p0, places=5)
            self.assertAlmostEqual(state[0][1], q0, places=10)
            self.assertAlmostEqual(state[0][0]/150., 7200+dt*(8-state[0][1]), places=8)
            self.assertAlmostEqual(state[-1][1], 5., places=10)
            for i, (p, q) in enumerate(state[:-1]):
                r, s = state[i+1]
                storage = S*L/n/(2*150000*dt) * (p+r-old[i][0]-old[i+1][0])
                inertia = L/n/(2*S*dt) * (q+s-old[i][1]-old[i+1][1])
                self.assertAlmostEqual(storage + s-q, 0., places=10)
                self.assertAlmostEqual(inertia + r-p, 0., places=7)

    def test_rejects_replaced_history_and_missing_release(self):
        expected = advance([(1080000.,4+j/4) for j in range(5)], 300, 8.)
        wrong = advance([(1080000.,5.)]*5, 300, 8.)
        points = [dict(pressure_pa_abs=p, mass_flow_kg_s=q, density_kg_m3=p/150000) for p,q in wrong]
        with self.assertRaises(ValueError):
            check_profile(points, expected)
        event = dict(constraints=["minimum_inventory"], time_s=5400, earliest_s=5400, latest_s=5400)
        row = dict(time_s=5700, tank_kg=7800., contact=event)
        check_restart(row, 300)
        for key, value in [("time_s",6000), ("contact",None), ("tank_kg",7200)]:
            with self.assertRaises(ValueError):
                check_restart(dict(row, **{key:value}), 300)
        with self.assertRaises(ValueError):
            audit(dict(schema="r05-pipe-day/v1",demand_kg_s=5,feed_until_s_kg_s=[[5400,2],[86400,5.2]]))

    def test_rejects_double_debit_even_if_global_stock_is_exact(self):
        step = dict(time_s=300, injected_kg=600., transferred_kg=1200.,
                    total_balance_kg=0., pipe_balance_kg=0.,
                    profile=[dict(mass_flow_kg_s=4.),dict(mass_flow_kg_s=5.)])
        balances(step,300,(18000,9000),8700,17400,600,1200,1200,1500)
        step["transferred_kg"] = 1500.
        with self.assertRaises(ValueError):
            balances(step,300,(18000,9000),8700,17400,600,1500,1200,1500)


if __name__ == "__main__":
    unittest.main()
