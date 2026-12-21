import unittest

from stocks import HERE, inventory, ledger, read


class PublishedInventory(unittest.TestCase):
    def setUp(self):
        self.day = read(HERE / "journee.json")
        self.result = read(HERE / "stocks.json")

    def test_exact_external_ledger(self):
        old = ledger(self.day, inventory(self.day))
        new = ledger(self.day, self.result["stocks_kg"])
        self.assertEqual(self.result["previous"], old)
        self.assertEqual(self.result["corrected"], new)
        self.assertEqual(old["above_limit"], 77)
        self.assertLessEqual(abs(new["final_kg"]), 1e-7)
        self.assertLess(new["max_abs_kg"], old["max_abs_kg"])

    def test_missing_and_modified_observation(self):
        stocks = self.result["stocks_kg"]
        with self.assertRaises(ValueError):
            ledger(self.day, stocks[:-1])
        stocks[-1] += 1e-5
        self.assertGreater(abs(ledger(self.day, stocks)["final_kg"]), 1e-7)

    def test_initial_value_is_specific_to_each_version(self):
        from bilan import compare
        from math import nextafter

        stocks = self.result["stocks_kg"]
        actions = read(HERE / "commandes.json")
        with self.assertRaisesRegex(ValueError, "stock initial"):
            compare(self.day, actions, compensated=True)
        self.day["initial_mass_kg"] = stocks[0]
        for step, value in zip(self.day["steps"], stocks[1:], strict=True):
            step["linepack_kg"] = value
        report = compare(self.day, actions, compensated=True)
        self.assertEqual(report["recomputed_final_balance_kg"], self.result["corrected"]["final_kg"])
        with self.assertRaisesRegex(ValueError, "stock initial"):
            compare(self.day, actions)
        self.day["initial_mass_kg"] = nextafter(stocks[0], 0.)
        with self.assertRaisesRegex(ValueError, "stock initial"):
            compare(self.day, actions, compensated=True)

    def test_graph_uses_published_inventories(self):
        from figure_stocks import chart
        from xml.etree import ElementTree

        graph = chart()
        self.assertEqual(graph, (HERE / "stocks.svg").read_text())
        self.assertEqual(len(ElementTree.fromstring(graph).findall(".//{*}circle")), 650)
