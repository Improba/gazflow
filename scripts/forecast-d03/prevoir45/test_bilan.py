import json
from unittest import TestCase
from xml.etree import ElementTree

from bilan import HERE, MODES, NAMES, chart


class Reproduction(TestCase):
    def test_comparison(self):
        data = json.loads((HERE / "bilan.json").read_text())
        self.assertEqual(list(data), list(MODES))
        for group in data.values():
            self.assertEqual(set(group), set(NAMES))
        all_cases = [case for group in data.values() for case in group.values()]
        faults = [case for case in all_cases if "pertes" in case]
        for cases, success, improved, scope, n in (
            (all_cases, (7, 12), 27, "reserve", 1416),
            (faults, (4, 2), 10, "pertes", 84),
        ):
            self.assertTrue(all(c[scope]["n"] == n for c in cases))
            self.assertEqual(sum(c[scope]["apres"] < c[scope]["avant"] for c in cases), improved)
            self.assertEqual(tuple(sum(not c[key] for c in cases)
                                   for key in ("refus_avant", "refus_apres")), success)
        output = chart(data)
        self.assertEqual(output, (HERE.parents[2] / "docs/assets/prevision-index.svg").read_text())
        self.assertEqual(len(ElementTree.fromstring(output).findall(".//{*}rect")), 15)
