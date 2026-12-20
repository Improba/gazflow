"""Small synthetic checks, independent of the Rust executable and coefficient archive."""
import json
import unittest
from decimal import Decimal as D

from check_inversion import GASES, evaluate, grid, invert, read, summarize


def observation(gas, t, p):
    return dict(preset=gas, temperature_k=t, pressure_pa=p, d_mol_l=1., m_g_mol=1.,
                slope=1e-9, raw_kg_m3=1., current_kg_m3=1., forward_kpa=p / 1000)


def encode(rows):
    return b"\n".join(json.dumps(r).encode() for r in rows)


class Inversion(unittest.TestCase):
    def test_independent_linear_pressure_and_slope(self):
        value, slope = invert(lambda rho: D(4)*rho, D(300))
        self.assertEqual(value, D(75))
        self.assertEqual(slope, D("0.25"))
        with self.assertRaises(ValueError):
            invert(lambda rho: rho, D(500))

    def test_grid_size_and_order(self):
        rows = [observation(*key) for key in grid()]
        self.assertEqual(len(read(encode(rows))), 300)
        with self.assertRaises(ValueError):
            read(encode(rows[:-1]))
        rows[1] = rows[0]
        with self.assertRaises(ValueError):
            read(encode(rows))

    def test_reject_altered_conversion_or_nonfinite_result(self):
        rows = [observation(*key) for key in grid()]
        for key, value in [("raw_kg_m3", 1.5), ("current_kg_m3", 1.01),
                           ("slope", float("inf")), ("forward_kpa", 20.)]:
            with self.subTest(field=key), self.assertRaises(ValueError):
                read(encode([dict(rows[0], **{key: value})] + rows[1:]))

    def test_negative_and_flat_steps_are_distinct(self):
        rows, refs = [], []
        for gas in GASES:
            for n in (-1, 0, 1):
                row = observation(gas, 265., 125000.+n)
                row.update(raw_kg_m3=4.-n, current_kg_m3=3.)
                rows.append(row)
                refs.append((D(3+n), D("1e-9")))
        for result in evaluate(rows, refs).values():
            self.assertEqual(result["negative_steps_before"], 2)
            self.assertEqual(result["negative_steps_after"], 0)
            self.assertEqual(result["increments"]["improved"], 2)
            self.assertGreater(result["increments"]["after_mean_ulp"], 0)

    def test_worse_points_are_preserved(self):
        rows = [observation(GASES[0], 265., p) for p in (1., 2., 3.)]
        result = summarize(rows, [10., 2., 1.], [1., 2., 3.])
        self.assertEqual(result["worse"], 1)
        self.assertEqual(result["unchanged"], 1)
        self.assertEqual(result["improved"], 1)
        self.assertEqual(result["largest_increase"]["pressure_pa"], 3.)


if __name__ == "__main__":
    unittest.main()
