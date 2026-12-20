import csv
import io
import json
import unittest

from extrema import P, Q, M, DAY, FINE, HOUR, STRIDE, audit, unique, validate


def day():
    p = {str(i): 6e6 for i in range(135)}
    q = {str(i): -1.0 for i in range(170)}
    return [{"time_s": t, P: p, Q: q, M: 1e6 - t} for t in range(0, DAY + 1, FINE)]


class Extrema(unittest.TestCase):
    def test_strict_bounds_and_distinct_hours(self):
        rows = day()
        rows[1][P] = {**rows[1][P], "1": 6e6 + 4, "2": 6e6 - 1}
        rows[2][P] = {**rows[2][P], "1": 6e6 - 3}
        rows[STRIDE][Q] = {**rows[STRIDE][Q], "2": -2}
        rows[STRIDE + 1][Q] = {**rows[STRIDE + 1][Q], "2": -6}
        rows[-2][M] = rows[-1][M] - 25
        out = io.StringIO()
        report = audit(rows, True, out)
        self.assertEqual(report["intervals"], 24)
        self.assertEqual(report["affected_starts_s"], [0, HOUR, DAY - HOUR])
        p, q, m = (report["fields"][f] for f in (P, Q, M))
        self.assertEqual((p["masked_min"], p["masked_max"], p["affected_pairs"]), (2, 1, 2))
        self.assertEqual(p["affected_starts_s"], [0])
        self.assertEqual(p["masked_fraction"], 3 / (2 * 24 * 135))
        self.assertEqual(p["by_id"]["1"]["masked_fraction"], 2 / 48)
        self.assertIsNone(p["by_id"]["0"]["worst"])
        self.assertEqual(q["worst"], dict(id="2", time_s=3675, start_s=3600, end_s=7200,
                                          excess=4, value=-6, left=-2, right=-1))
        self.assertEqual(m["worst"]["excess"], 25)
        self.assertEqual(m["worst"]["time_s"], DAY - FINE)
        out.seek(0)
        self.assertEqual(sum(1 for _ in csv.DictReader(out)), 24 * (135 + 170 + 1))

    def test_omitted_hour_and_descending_endpoints(self):
        rows = day()
        rows[1][M] = 9e6
        rows[STRIDE + 1][M] = rows[STRIDE][M]  # borne atteinte, sans dépassement
        rows[2 * STRIDE + 1][M] = rows[2 * STRIDE][M] + 8
        report = audit(rows[1:])
        self.assertTrue(report["first_hour_excluded"])
        self.assertEqual(report["intervals"], 23)
        m = report["fields"][M]
        self.assertEqual(m["affected_starts_s"], [7200])
        self.assertEqual(m["worst"]["time_s"], 7275)
        self.assertEqual(m["worst"]["excess"], 8)
        self.assertIsNone(m["peaks"]["below"])

    def test_bad_grid_and_values(self):
        rows = day()
        for bad in (rows[:-1], rows[2:], [*rows[:1], rows[0], *rows[2:]]):
            with self.assertRaises(ValueError):
                validate(bad)
        for field, value in ((P, {"z": 1}), (Q, {**rows[1][Q], "2": float("inf")}),
                             (M, float("nan")), (M, True), (M, -1), ("time_s", 75.01),
                             (P, {**rows[1][P], "0": 0})):
            with self.subTest(field=field), self.assertRaises(ValueError):
                validate([rows[0], {**rows[1], field: value}, *rows[2:]])
        changed = dict(rows[1][Q])
        changed["extra"] = changed.pop("1")
        with self.assertRaises(ValueError):
            validate([rows[0], {**rows[1], Q: changed}, *rows[2:]])
        with self.assertRaises(ValueError):
            json.loads('{"node": 0, "node": 1}', object_pairs_hook=unique)


if __name__ == "__main__":
    unittest.main()
