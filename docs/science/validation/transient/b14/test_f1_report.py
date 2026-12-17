"""Cross-check a synthetic browser log against nine complete reference calculations."""
from copy import deepcopy
from hashlib import sha256
import json
import unittest

from check_active_day import ACTIVE, VARIANTS
from test_active_day import complete
from f1_report import reconcile


def example():
    cases, studies, browser = [], [], []
    for size, names in ACTIVE.items():
        for variant in VARIANTS:
            key = f"{size}-{variant}"
            network = sha256(str(size).encode()).hexdigest()
            boundaries = sha256(key.encode()).hexdigest()
            row = complete()
            station = next(iter(row["balance"]["stations"].values()))
            row["balance"]["stations"] = {name: station for name in names}
            row.update(size=size, variant=variant,
                       stamp=dict(network_sha256=network, boundaries_sha256=boundaries))
            cases.append(row)
            studies.append(dict(size=size, variant=variant, network_sha256=network))
            browser.append(dict(network=f"GasLib-{size}", variant=variant, status="converged",
                                time_s=86400, steps=288, equilibrium=True, terminal_matches=True, linepack_kg=1001.,
                                network_sha256=network, zip_sha256=boundaries, issues=[],
                                elapsed_ms=60000, second_ms=60000, run=key,
                                replayId="again-"+key, coldId="cold-"+key))
        browser.append(dict(network=f"GasLib-{size}", studies_ms=360000,
                            within_budget=True, flagged=0))
    pack = json.dumps(dict(studies=studies, duration_s=86400, schema_version="gazflow-active-day/v1")).encode()
    for record in browser:
        record.update(schema_version="gazflow-active-day/v1", file_sha256=sha256(pack).hexdigest())
    return pack, cases, deepcopy(cases), browser


class Proof(unittest.TestCase):
    def test_missing_or_different_stream_cannot_pass(self):
        for flag in [False, None, 1]:
            values = example()
            if flag is None:
                del values[-1][0]["terminal_matches"]
            else:
                values[-1][0]["terminal_matches"] = flag
            report = reconcile(*values)
            self.assertTrue(report["timing_passed"])
            self.assertFalse(report["all_checks_passed"])
            self.assertEqual(report["studies"][0]["differences"], ["Flux terminal et export"])

    def test_exact_budget(self):
        data = reconcile(*example())
        self.assertTrue(data["all_checks_passed"])
        self.assertEqual(len(data["studies"]), 9)

    def test_stale_mixed_or_missing_record(self):
        for change in ({"file_sha256": "f" * 64}, {"elapsed_ms": float("nan")},
                       {"variant": "peak"}, {"zip_sha256": "?"}, {"run": "again-11-nominal"},
                       {"network_sha256": "a" * 64}, {"second_ms": None}, {"coldId": None}):
            with self.subTest(change=change):
                values = example()
                values[-1][0].update(change)
                with self.assertRaises(ValueError):
                    reconcile(*values)
        values = example()
        values[-1].pop()
        with self.assertRaises(ValueError):
            reconcile(*values)

    def test_aggregate_cannot_override_raw_evidence(self):
        values = example()
        values[-1][0]["elapsed_ms"] += 1
        with self.assertRaises(ValueError):
            reconcile(*values)
        values[-1][3]["within_budget"] = False
        report = reconcile(*values)
        self.assertFalse(report["all_checks_passed"])
        self.assertFalse(report["timing_passed"])
        self.assertTrue(report["physical_passed"])

    def test_machine_and_stock_are_not_covered_by_time_alone(self):
        for change in ({"linepack_kg": 1000}, {"steps": 287}, {"equilibrium": False}):
            values = example()
            values[-1][0].update(change)
            report = reconcile(*values)
            self.assertTrue(report["timing_passed"])
            self.assertFalse(report["agrees_with_reference"])
            self.assertFalse(report["all_checks_passed"])
        values = example()
        for rows in values[1:3]:
            rows[0]["pressure_min_pa"] = -2
        report = reconcile(*values)
        self.assertFalse(report["physical_passed"])
        self.assertFalse(report["all_checks_passed"])

    def test_changed_second_reference(self):
        values = example()
        values[2][-1]["trace_sha256"] = "b" * 64
        with self.assertRaises(ValueError):
            reconcile(*values)
