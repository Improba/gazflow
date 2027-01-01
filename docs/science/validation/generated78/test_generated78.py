"""Positive and negative controls for the 78 protocol, independent of solver outcomes."""
from copy import deepcopy
import gzip
import json
import math
import unittest

import score


def exact_matrix():
    """Pass the full matrix with exact port histories and synthetic zero gaps."""
    matrix = []
    for name, case in score.inputs().items():
        edges = case["network"]["edges"]
        rows = []
        for tick, (p, q, m) in enumerate(score.loop.reference(case, 8)):
            flows = {e["id"]: [q[e["id"], e[k]] for k in ("from", "to")] for e in edges}
            rows.append([tick/8, {n: 3e6+x for n, x in p.items()}, flows, m])
        for change in score.CHANGES:
            audit = dict.fromkeys(score.AUDIT, 0.) | {"reversal": True}
            data = {"rows": rows} if change == "baseline" else {"gap": [0., 0., 0.]}
            matrix.append({"id": name, "change": change, "audit": audit, **data})
    return matrix


class GeneratedNetworks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.matrix = exact_matrix()

    def test_exact_controls_and_boundary_values_pass(self):
        matrix = deepcopy(self.matrix)
        matrix[1]["gap"] = list(score.GAPS.values())
        matrix[1]["audit"].update(score.AUDIT)
        report = score.score(matrix)
        self.assertTrue(all(not run["failed"] for case in report.values() for run in case.values()))

    def test_duplicate_missing_and_nonfinite_records(self):
        for matrix in (self.matrix[:-1], self.matrix + self.matrix[:1]):
            with self.assertRaises(ValueError):
                score.score(matrix)
        for value in (math.inf, math.nan, -1., False):
            with self.assertRaises(ValueError):
                score.score([self.matrix[0], self.matrix[1] | {"gap": [0., value, 0.]},
                             *self.matrix[2:]])
        with self.assertRaises(ValueError):
            score.unique([("gap", 0), ("gap", 1)])

    def test_tolerance_labels_cannot_be_mixed(self):
        matrix = [row | {"relative_tolerance": 1e-10} for row in self.matrix]
        with self.assertRaises(ValueError):
            score.score(matrix)
        with self.assertRaises(ValueError):
            score.score([*matrix[:-1], self.matrix[-1]], tight=True)

    def test_failed_checks_are_independent(self):
        matrix = deepcopy(self.matrix)
        matrix[0]["rows"][1][1]["n1"] += 1e5
        matrix[0]["rows"][2][3] += 0.01
        matrix[1]["audit"].update(node_kg_s=1e-7, reversal=False)
        matrix[2]["gap"] = [0.002, 2e-8, 2e-7]
        matrix[3]["audit"].update(step_kg=2e-7, cumulative_kg=2e-7)
        case = score.score(matrix)[matrix[0]["id"]]
        self.assertEqual(case["baseline"]["failed"], ["signals", "inventory_kg"])
        self.assertEqual(case["relabel"]["failed"], ["reversal", "node_kg_s"])
        self.assertEqual(case["reverse"]["failed"], list(score.GAPS))
        self.assertEqual(case["combined"]["failed"], ["step_kg", "cumulative_kg"])
        self.assertFalse(case["invert"]["failed"])

    def test_stopped_baseline_prevents_pairing(self):
        first = self.matrix[0]
        stop = {"id": first["id"], "change": "baseline", "error": "step budget"}
        case = score.score([stop, *self.matrix[1:]])[first["id"]]
        self.assertEqual(case["baseline"]["failed"], ["incomplete"])
        for change in score.CHANGES[1:]:
            self.assertEqual(case[change]["failed"], ["missing baseline"])

    def test_implicit_and_explicit_zero_injections_have_identical_wave_histories(self):
        omitted = {}
        for name, case in score.inputs().items():
            explicit = score.explicit_leaves(case)
            if explicit == case:
                continue
            before, after = [data["conditions"][0]["mass_injection_kg_s"]
                             for data in (case, explicit)]
            omitted[name] = after.keys() - before.keys()
            self.assertEqual(score.loop.reference(case, 8), score.loop.reference(explicit, 8))
        expected = {f"tree-{index}-{load}": nodes for load in ("swing", "pulse")
                    for index, nodes in ((1, {"n2"}), (2, {"n3", "n4"}))}
        self.assertEqual(omitted, expected)

    def test_published_tables_follow_the_archived_measurements(self):
        rows = score.records(score.HERE / "trace.log.gz")
        tables = score.summary(score.score(rows))
        text = (score.HERE / "README.md").read_text(encoding="utf-8")
        for table in tables.split("\n\n"):
            self.assertIn(table, text)

    def test_secondary_archive_keeps_all_outcomes_and_matches_the_tables(self):
        with gzip.open(score.HERE / "tolerance.json.gz", "rt") as stream:
            report = json.load(stream, object_pairs_hook=score.unique)
        self.assertEqual(report.keys(), score.inputs().keys())
        for case in report.values():
            self.assertEqual(set(case), set(score.CHANGES))
        text = (score.HERE / "tolerance.md").read_text(encoding="utf-8")
        for table in score.summary(report, tight=True).split("\n\n"):
            self.assertIn(table, text)

    def test_similarity_of_exact_waves(self):
        for case in score.inputs().values():
            original = score.loop.reference(case, 8)
            for length, amplitude in ((0.5, 1.), (2., 1.), (1., -1.5)):
                scaled = deepcopy(case)
                for edge in scaled["network"]["edges"]:
                    edge["length_m"] *= length
                    edge["diameter_m"] *= length
                for row in scaled["conditions"]:
                    row["time_s"] *= length
                    loads = row["mass_injection_kg_s"]
                    for n in loads:
                        loads[n] *= amplitude*length**2
                scaled = score.loop.reference(scaled, int(8/length))
                rest = original[0][2]
                for (p, q, m), (other_p, other_q, other_m) in zip(original, scaled, strict=True):
                    self.assertAlmostEqual(other_m, (rest + amplitude*(m-rest))*length**3)
                    for n in p:
                        self.assertAlmostEqual(other_p[n], amplitude*p[n])
                    for port in q:
                        self.assertAlmostEqual(other_q[port], amplitude*q[port]*length**2)


if __name__ == "__main__":
    unittest.main()
