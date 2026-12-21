import math
from pathlib import Path
import unittest
from xml.etree import ElementTree

import formes


class Formes(unittest.TestCase):
    def test_limit(self):
        for graph in formes.GRAPHS.values():
            gamma = graph[4]
            self.assertAlmostEqual(formes.ratio(0., gamma), (2/(gamma + 1))**(2*gamma/(gamma - 1)))
            self.assertEqual(formes.ratio(1., gamma), 1.)
        for bad in (-1, 1.01, math.nan):
            with self.assertRaises(ValueError):
                formes.ratio(bad, 1.3)

    def test_traces(self):
        for gas, count, mae in [('CH4', 41, 1.5326), ('Ar', 12, 1.6079)]:
            c, p, rows = formes.evaluate(gas)
            self.assertEqual(len(rows), count)
            self.assertTrue(all(0 < r[1] < 1 and 0 < r[2] < 1 for r in rows))
            self.assertTrue(300 < c < 400 and 7 < p < 9)
            self.assertAlmostEqual(formes.summary(rows)[2], mae, places=4)
            self.assertEqual(formes.summary(rows)[-1], 0)
            for i in formes.GRAPHS[gas][-1]:
                part = [r for r in rows if r[0] == i]
                self.assertTrue(all(a[1] < b[1] and a[2] < b[2] for a, b in zip(part, part[1:])))

    def test_pressure_origin(self):
        rows = formes.evaluate('CH4', .101325)[2]
        self.assertEqual(formes.summary(rows)[-1], 1)
        self.assertEqual([r[0] for r in rows if r[-1]], [55])

    def test_figure(self):
        text = formes.chart()
        self.assertEqual(text, Path(__file__).with_name('formes.svg').read_text())
        self.assertEqual(len(ElementTree.fromstring(text).findall('.//{*}circle')), 53)
