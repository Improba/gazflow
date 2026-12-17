"""Independent R10 fixture, defined without GazFlow or a numerical pipe solver."""
from math import log10, pi, sqrt
from unittest import TestCase, main

UNITS = {"a": (3_500_000, 1_000, 12), "b": (3_600_000, 2_000, 15)}
GRID = (6, 6.54, 6.55, 6.6, 7, 7.7, 7.96, 7.98, 8)
GEOMETRIES = {"base": 0.20, "larger": 0.22}
OUTAGES = ("nominal", "a", "b", "station", "pipe", "entry")


def physical(machine, diameter, rate):
    """Pressure in Pa, consumption and gross injection in kg/s, cost in EUR/h."""
    outlet, input_kw, fixed = UNITS[machine]
    darcy = (-2 * log10(0.0001 / diameter / 3.7)) ** -2
    coefficient = darcy * 2500 * 500 * 300 / (diameter * (pi * diameter**2 / 4) ** 2)
    fuel = 1000 * input_kw / 50_000_000
    return {
        "pressure_pa": sqrt(outlet**2 - coefficient * rate**2),
        "fuel": fuel,
        "gross": rate + fuel,
        "eur_h": fixed + 0.05 * input_kw,
        "pressure_bound": sqrt((outlet**2 - 3_300_000**2) / coefficient),
    }


def available(outage):
    return [m for m in UNITS if outage in ("nominal", "a", "b") and m != outage]


def winner(diameter, outage, rate):
    points = {m: physical(m, diameter, rate) for m in available(outage)}
    return min((m for m, p in points.items()
                if p["gross"] <= 8 and p["pressure_pa"] >= 3_300_000),
               key=lambda m: points[m]["eur_h"], default=None)


def present_cost(upgrade):
    total = 4000 / 1.1**5 if upgrade else 0
    for year, demand in [(0, 6), (5, 7)]:
        diameter = 0.22 if upgrade and year == 5 else 0.20
        chosen = winner(diameter, "nominal", demand)
        total += 100 * physical(chosen, diameter, demand)["eur_h"] / 1.1**year
    return total


class Reference(TestCase):
    def test_graph_is_not_a_pressure_certificate(self):
        for rate, expected in [(6.54, 3300469.80050), (6.55, 3299840.63146)]:
            p = physical("a", 0.20, rate)
            self.assertAlmostEqual(p["pressure_pa"], expected, places=4)
            self.assertLess(p["gross"], 8)
            self.assertAlmostEqual(p["pressure_bound"], 6.547468624296, places=10)
        self.assertEqual(winner(0.20, "b", 6.54), "a")
        self.assertIsNone(winner(0.20, "b", 6.55))
        self.assertEqual(winner(0.20, "nominal", 7), "b")
        self.assertEqual(winner(0.22, "b", 7.7), "a")

    def test_combustion_is_not_delivered(self):
        for m, consumption in [("a", 0.02), ("b", 0.04)]:
            p = physical(m, 0.22, 8)
            self.assertGreater(p["pressure_pa"], 3_300_000)
            self.assertEqual(p["fuel"], consumption)
            self.assertGreater(p["gross"], 8)
            self.assertIsNone(winner(0.22, "nominal", 8))

    def test_enumerated_maxima(self):
        expected = [[7.96, 7.96, 6.54, 0, 0, 0], [7.98, 7.96, 7.98, 0, 0, 0]]
        for diameter, row in zip(GEOMETRIES.values(), expected, strict=True):
            for outage, best in zip(OUTAGES, row, strict=True):
                accepted = [q for q in GRID if winner(diameter, outage, q)]
                self.assertEqual(max(accepted, default=0), best)

    def test_same_service_and_discount_date(self):
        self.assertAlmostEqual(present_cost(False), 13340.59521518, places=7)
        self.assertAlmostEqual(present_cost(True), 12533.39749520, places=7)
        self.assertAlmostEqual(present_cost(False) - present_cost(True), 1300 / 1.1**5)


if __name__ == "__main__":
    main()
