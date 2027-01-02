"""Controls on policy, solver work and audit propagation."""
import gzip
import json
import unittest

import paired88
import score
from test_generated78 import exact_matrix


class PairedScaling(unittest.TestCase):
    def setUp(self):
        self.rows = [row | dict(newton_policy="Refine", relative_tolerance=1e-8, factorizations=i)
                     for i, row in enumerate(exact_matrix())]

    def test_preserve_work_and_unavailable_pairs(self):
        first = self.rows[0]
        self.rows[0] = {k: first[k] for k in ("id", "change", "newton_policy", "relative_tolerance")}
        self.rows[0]["error"] = "interrupted"
        result = paired88.evaluate(self.rows, "Refine")[first["id"]]
        self.assertEqual(result["baseline"]["failed"], ["incomplete"])
        self.assertNotIn("factorizations", result["baseline"])
        self.assertEqual(result["relabel"]["failed"], ["missing baseline"])
        self.assertEqual(result["relabel"]["factorizations"], 1)

    def test_reject_mixed_policy_and_invalid_counts(self):
        for bad in (dict(newton_policy="Auto"), dict(relative_tolerance=1e-10),
                    dict(factorizations=-1), dict(factorizations=True), dict(factorizations=None)):
            with self.assertRaises(ValueError):
                paired88.evaluate([self.rows[0] | bad, *self.rows[1:]], "Refine")


class PublishedScaling(unittest.TestCase):
    def test_report_and_all_comparisons_are_preserved(self):
        with gzip.open(score.HERE / "paired88.json.gz", "rt") as source:
            pair = json.load(source, object_pairs_hook=score.unique)
        self.assertEqual(set(pair), {"Auto", "Refine"})
        for result in pair.values():
            self.assertEqual(result.keys(), score.inputs().keys())
            for case in result.values():
                self.assertEqual(set(case), set(score.CHANGES))
                for run in case.values():
                    if "incomplete" not in run["failed"]:
                        self.assertGreaterEqual(run["factorizations"], 0)
        # The immutable control should reproduce the earlier 78 verdict. JSON
        # round-tripping converts the scorer's tuple probe names to arrays.
        original = score.score(score.records(score.HERE / "trace.log.gz"))
        for name, case in pair["Auto"].items():
            for change, run in case.items():
                outcome = {k: v for k, v in run.items() if k != "factorizations"}
                self.assertEqual(outcome, json.loads(json.dumps(original[name][change])))
        note = score.HERE.parents[1] / "model" / "scaling87.md"
        self.assertIn(paired88.comparison(pair), note.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
