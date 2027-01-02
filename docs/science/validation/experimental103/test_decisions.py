"""Small independent examples, plus an offline audit of archived decisions."""

import json
import unittest

from check import (
    HERE, MEASURED, PLAN, SCENARIOS, STEEL, STEP_MS, TUBE, envelope, evaluate,
    score, sealed, sensitivity, trigger,
)


class Decisions(unittest.TestCase):
    def test_persistence(self):
        self.assertEqual(trigger([5, 5, 5], 5), 72)
        self.assertEqual(trigger([6, 6, 4, 5, 6, 7, 1], 5), 75)
        self.assertIsNone(trigger([6, 6, 4, 5, 6], 5))
        self.assertEqual(trigger([4, 4, 4], 5, 1), 72)
        self.assertIsNone(trigger([5, 5, 5], 5, -0.6))

    def test_censoring_and_grid_resolution(self):
        mixed = [None if a < 0 else 76 for _, a in SCENARIOS]
        self.assertEqual(envelope(mixed, 0), (76, 76))
        self.assertEqual(envelope(mixed, 0.6), (76, None))
        rows = [dict(ideal=p, steel=p, observed=[o]*15) for p, o in
                [(72, 81), (None, 77), (83, None), (73, 75), (76, 75), (78, 75), (None, None)]]
        rows.append(dict(ideal=77, steel=None, observed=mixed))
        self.assertEqual(score(rows, "steel", 0), dict(
            both=4, neither=1, predicted_only=1, observed_only=2, earliest=1,
            timed=3, beyond_one=2, mae_ms=round(2*STEP_MS, 6),
            min_ms=round(-2*STEP_MS, 6), max_ms=round(3*STEP_MS, 6),
        ))
        summary = sensitivity(rows, 1.2)
        self.assertEqual((summary["absent"], summary["certain"], summary["ambiguous"]), (2, 5, 1))
        self.assertEqual(summary["ideal"], dict(predicted_only=1, observed_only=1,
                                                timed=3, early=1, late=1))
        self.assertEqual(summary["steel"], summary["ideal"])

    def test_archived_ranks(self):
        sealed(HERE / "protocol.md", PLAN)
        report = json.loads((HERE / "results.json").read_bytes())
        rows = report["ranks"]
        self.assertEqual(report, evaluate(rows))
        taps = json.loads(sealed(TUBE / "mesures/mesures.json", MEASURED))["channels"]
        steel = json.loads(sealed(TUBE / "paroi/resultats.json", STEEL))["steel_drops_bar"]
        expected = [(n, level) for n in taps for level in range(5, 41, 5)]
        self.assertEqual([(r["sensor"], r["bar"]) for r in rows], expected)
        for row in rows:
            name, level = row["sensor"], row["bar"]

            def first(series, offset):
                return next((i+72 for i in range(49) if min(series[i:i+3])+offset >= level), None)

            observations = taps[name]["drops_bar"]
            self.assertEqual(row["observed"], [first(observations[str(s)], a) for s, a in SCENARIOS])
            self.assertEqual(row["steel"], first(steel[name], 0))
            self.assertTrue(row["ideal"] is None or 72 <= row["ideal"] <= 120)


if __name__ == "__main__":
    unittest.main()
