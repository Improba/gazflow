"""Contrôles du réducteur sans exécuter le banc."""

from copy import deepcopy
import json
import unittest

import pool66 as pool
from test_paires59 import row


def sample(pair, caller):
    item = row(("isothermal", "embedded", pair, "default"))
    item.pop("key")
    item.update(pair=pair, caller=caller)
    record = item["record"]
    record.update(pool.BASE["inputs"])
    detail = deepcopy(pool.TARGET)
    record.update(detail=detail, duration_ms=1500 if not pair else 900 if caller == "pool" else 1000)
    record["station_commands"] = {k: {"command": "forced_bypass"} for k in detail["station_modes_at_end"]}
    detail.update(requested_newton_policy="auto", initializer_ms=1)
    detail["proof"].update(worker_index=None if caller == "main" else pair % 2, newton_default=True)
    return item


class PoolComparison(unittest.TestCase):
    def setUp(self):
        self.rows = [sample(*key) for key in pool.schedule(2)]

    def test_paired_statistics_exclude_warmup_and_replay_stably(self):
        self.assertEqual(len(list(pool.schedule(20))), 42)
        self.assertEqual([r["caller"] for r in self.rows],
                         ["main", "pool", "pool", "main", "main", "pool"])
        report = pool.analyze(self.rows, 2)
        self.assertEqual(report, pool.analyze(self.rows, 2))
        self.assertEqual(report["pool"]["duration_ms"]["values"], [900, 900])
        self.assertEqual(report["pool"]["under_2_s"], 2)
        change = report["duration_ms_paired_change_percent"]
        self.assertAlmostEqual(change["median"], -10)
        self.assertEqual(change["faster_pairs"], 2)
        self.assertFalse(report["performance_qualified"])
        for bad in (self.rows[:-1], self.rows[::-1], self.rows + self.rows):
            with self.assertRaises(ValueError):
                pool.analyze(bad, 2)

    def test_rejects_mismatches_even_at_warmup(self):
        for index, key, value in [(0, "worker_index", 0), (1, "worker_index", None),
                                  (1, "worker_index", False), (1, "worker_index", 2),
                                  (3, "newton_default", False), (5, "series_sha256", "d" * 64)]:
            altered = deepcopy(self.rows)
            altered[index]["record"]["detail"]["proof"][key] = value
            with self.subTest(key=key, index=index), self.assertRaises(ValueError):
                pool.analyze(altered, 2)

    def test_rejects_changed_binary_and_common_drift(self):
        bad = deepcopy(self.rows)
        bad[-1]["binary_sha256"] = "b" * 64
        with self.assertRaises(ValueError):
            pool.analyze(bad, 2)
        for key in ["conditions_hash", "network_hash", "linepack_balance_error_kg"]:
            bad = deepcopy(self.rows)
            for item in bad:
                record = item["record"]
                if key in record:
                    record[key] = "d" * 64
                else:
                    record["detail"][key] += 1e-12
            with self.subTest(key=key), self.assertRaises(ValueError):
                pool.analyze(bad, 2)


class PublishedComparison(unittest.TestCase):
    def test_published_statistics_and_reference(self):
        report = json.loads((pool.HERE / "pool66.json").read_bytes())
        self.assertEqual(report["identity"], pool.TARGET)
        self.assertEqual(report["inputs"], pool.BASE["inputs"])
        self.assertEqual(report["settings"], pool.ENV)
        self.assertEqual(report["first_measured_order"], ["pool", "main"])
        self.assertFalse(report["performance_qualified"])
        self.assertEqual((report["pairs"], report["warmup_pairs"]), (20, 1))
        workers = report["pool_worker_including_warmup"]
        self.assertEqual(len(workers), 21)
        self.assertTrue(all(type(w) is int and w in (0, 1) for w in workers))
        for caller in pool.ARMS:
            arm = report[caller]
            for field in ("duration_ms", "cpu_s", "elapsed_s", "peak_rss_kib"):
                values = arm[field]["values"]
                self.assertEqual(len(values), 20)
                self.assertEqual(arm[field], pool.metrics(values))
            self.assertEqual(arm["under_2_s"], sum(v < 2000 for v in arm["duration_ms"]["values"]))
        for field in ("duration_ms", "cpu_s"):
            main, worker = (report[name][field]["values"] for name in pool.ARMS)
            changes = [100 * (y / x - 1) for x, y in zip(main, worker, strict=True)]
            stats = pool.metrics(changes)
            stats["faster_pairs"] = sum(v < 0 for v in changes)
            stats["median_by_first"] = {
                "main": pool.metrics(changes[1::2])["median"],
                "pool": pool.metrics(changes[::2])["median"],
            }
            self.assertEqual(report[field + "_paired_change_percent"], stats)


if __name__ == "__main__":
    unittest.main()
