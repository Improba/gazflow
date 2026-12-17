"""C12 independent falsification examples, independent of the Rust solver."""
import unittest

from audit import balance, compare, limit, required_rate, matching_schedule


class Controls(unittest.TestCase):
    def test_fixed_anchor_cannot_pay_the_fuel(self):
        balance(100.2, 100, 0.2)
        with self.assertRaises(ValueError):
            balance(100, 100, 0.2)

    def test_augmented_delivery_cannot_pass_as_a_public_flow(self):
        self.assertEqual(required_rate("sink_128", 0.0, False), 0.0)
        self.assertEqual(required_rate("sink_128", 0.0, True), -64.0)
        self.assertEqual(required_rate("source_26", 0.0, True), 64.0)

    def test_anchor_out_of_bounds(self):
        limit(8_390_000, 201_330, 8_421_325, "source_28")
        for value in (8_421_327, float("nan")):
            with self.assertRaises(ValueError):
                limit(value, 201_330, 8_421_325, "source_28")

    def test_no_inventory_credit(self):
        first = {"stock_kg": 1000, "delivered_kg_s": 100}
        compare(first, first)
        for key in ("stock_kg", "delivered_kg_s"):
            with self.assertRaises(ValueError):
                compare(first, {**first, key: first[key] - 2})

    def test_rejects_an_undisclosed_adjustment(self):
        def row(stock, anchor):
            return {"status": "verified", "stock_kg": stock, "anchor_pa": anchor, "delivered_kg_s": 100}

        rows = [None, None, row(5000, 8.39e6), row(5010, 8.39e6), row(4990, 8.38e6),
                row(5000, 8.385e6)]
        self.assertTrue(matching_schedule(rows, 2))
        rows[-1]["anchor_pa"] += 500
        with self.assertRaises(ValueError):
            matching_schedule(rows, 2)
