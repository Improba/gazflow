"""Reproduce the enclosure, force rejection cases, check the exact lossless limit."""
from decimal import Decimal as D, localcontext
from fractions import Fraction as F
import hashlib
import json
import unittest

from service import (HERE, S, ZERO, check_ports, orders, overlap, point, ratio,
                     report, solve, source, times, valve)


def lossless(t, commands):
    """Case B to 16 s by method of steps, integrating the delayed signal."""
    def step(x):
        return 4*(1-(-max(D(0), x)/4).exp())

    def ramp(x):
        return 4*(max(D(0), x)-step(x))

    def step2(x):
        return 4*(step(x)-max(D(0), x)*(-x/4).exp())

    def ramp2(x):
        return 4*(ramp(x)-step2(x))

    def supply(x, kernel):
        return sum((-1)**i*(kernel(x-a-4)-kernel(x-a-8))
                   for i, a in enumerate(commands))

    return (D("4.5")*(step(t)-step(t-4)) - supply(t, ramp) + supply(t-8, ramp)
            + (D("4.5")*(step2(t-8)-step2(t-12))-supply(t-8, ramp2))/2)


class Service(unittest.TestCase):
    def test_protocol(self):
        self.assertEqual(hashlib.sha256((HERE/"criteres.md").read_bytes()).hexdigest(),
                         "b84d747dee8d45d0ad3623f3348707a1ed2e431e03667d9d67e9b37f53a9e1fc")

    def test_rounding_and_signed_source(self):
        for a in ((-3*S, -S), (-S, 2*S), (S+1, 2*S)):
            b = (2800*S+1, 2801*S)
            for x in a:
                for y in b:
                    for got, exact in ((ratio(a, b), F(x*S, y)), (times(a, b), F(x*y, S))):
                        self.assertLessEqual(got[0], exact)
                        self.assertLessEqual(exact, got[1])
                    got = source(a, b, point(2812*S), point(5*S))
                    exact = 5*(F(9*S, 2812) - F(x*abs(x), y))
                    self.assertLessEqual(got[0], exact)
                    self.assertLessEqual(exact, got[1])
        with self.assertRaises(ValueError):
            ratio(point(-S), (0, S))

    def test_ramp_and_hysteresis_fail_closed(self):
        t = 2*S
        self.assertEqual(valve(t, [(t-1, t+1)], 2, 20), ((0, 2), (0, 2*S)))
        self.assertEqual(valve(5*S, [point(t), point(4*S)], 2, 20),
                         (point(2*S), point(-2*S)))
        ambiguous = (point(5*S), (-1, 1), (0, 5*S), ZERO)
        with self.assertRaisesRegex(ValueError, "ambigu"):
            orders([ambiguous], 20, 2)
        direct = (point(5*S), point(100*S), (0, 5*S), ZERO)
        reverse = (point(3*S), point(-40*S), (3*S, 5*S), ZERO)
        with self.assertRaisesRegex(ValueError, "superposées"):
            orders([direct, reverse], 20, 2)
        with self.assertRaisesRegex(ValueError, "disjoints"):
            overlap((1, 2), (3, 4))

    def test_stock_and_ports(self):
        for box, flow in (((0, 12*S), ZERO), ((-750*S, 0), ZERO), (ZERO, (0, 10*S)),
                          (ZERO, (-7*S, -6*S))):
            with self.assertRaises(ValueError):
                check_ports(box, flow, 3*S)
        check_ports(ZERO, (-7*S+1, 10*S-1), 3*S)

    def test_no_friction_return(self):
        events, history, _ = solve("B", 20, friction=False)
        with localcontext() as ctx:
            ctx.prec = 45
            commands = []
            for i, (start, end) in enumerate(((1, 2), (7, 8), (14, 15))):
                a, b = D(start), D(end)
                level = 5 if i != 1 else 3
                for _ in range(90):
                    m = (a+b)/2
                    if (lossless(m, commands) < level) == (i != 1):
                        a = m
                    else:
                        b = m
                commands.append((a+b)/2)
                self.assertLessEqual(events[i][0], S*commands[-1])
                self.assertLessEqual(S*commands[-1], events[i][1])
            for i, (loss, _, _, _) in enumerate(history, 1):
                exact = S*lossless(D(i)/20, commands)
                self.assertLessEqual(loss[0], exact)
                self.assertLessEqual(exact, loss[1])

    def test_removing_friction_can_lose_service(self):
        with self.assertRaisesRegex(ValueError, "butée de stock"):
            solve("A", 20, friction=False)

    def test_published(self):
        expected = json.loads((HERE/"resultats.json").read_text())
        for case, due in (("A", 68), ("B", 66)):
            data = report(case)
            self.assertEqual(data, expected[case])
            self.assertEqual(data["delivery_kg"], due)
            self.assertGreater(data["first_possible_effect_us"][0], 16_000_000)
            for lo, hi in data["euler_minus_continuous_us"] + data["final_euler_minus_continuous_mg"]:
                self.assertTrue(0 < lo < hi)


if __name__ == "__main__":
    unittest.main()
