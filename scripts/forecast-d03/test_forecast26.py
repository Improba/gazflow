"""Small synthetic fixtures only. These tests never open an ODRÉ export."""
import csv
from dataclasses import replace
from datetime import date, timedelta
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import audit26 as audit
import evaluate26 as calc
from forecast import HOUR
from protocol26 import (SOURCES, SEED, START, STOP, ZONE, load_new, origins, peak,
                        row_slots, verify)

DAY = 24 * HOUR


def observations(days):
    source = []
    for day in range(days):
        times, end = row_slots(SEED + timedelta(days=day), 0, ZONE)
        source.extend((t, end, float((day * 57 + i * i) % 97)) for i, t in enumerate(times))
    return source


def forecast(data, method="persistence", hours=241):
    return list(calc.forecasts(data, method, (audit.midnight(SEED) + i * HOUR for i in range(hours))))


def synthetic_row(day, operator, status="Définitif", hour=None, region="76"):
    result = {"date": day, "operateur": operator, "statut": status,
              "code_region": region, "conso_journaliere_mwh_pcs_0degc": "24"}
    result.update({f"{h:02}_00": "" if h == hour else "1" for h in range(24)})
    return result


def imported(rows, spec):
    with TemporaryDirectory() as work:
        path = Path(work) / "generated.csv"
        with path.open("w", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=rows[0], delimiter=";")
            writer.writeheader()
            writer.writerows(rows)
        return load_new(path, spec)


class Timeline(unittest.TestCase):
    def test_future_labels_and_corrections_never_modify_issued_forecasts(self):
        for scenario in ("main", "sensitivity"):
            measurements = calc.observations(observations(19), scenario)
            boundary = audit.midnight(SEED) + 384 * HOUR
            changed = [replace(row, value=row.value + 90000) if row.received > boundary else row
                       for row in measurements]
            for method in ("persistence", "calendar_residual"):
                before = forecast(measurements, method, 385)
                self.assertEqual(before, forecast(changed, method, 385))
                self.assertIsNotNone(before[-1][6])
                self.assertTrue(all(t <= boundary for t in (before[-1][2], before[-1][5], before[-1][8])))
                self.assertNotEqual(forecast(measurements, method, 409)[-1],
                                    forecast(changed, method, 409)[-1])

    def test_delayed_receipt_and_admission_at_exact_time(self):
        rows = calc.observations(observations(12), "main")
        delayed = rows.copy()
        delayed[200] = replace(rows[200], value=123456., received=rows[221].received)
        removed = rows[:200] + rows[201:]
        before = forecast(delayed)
        without = forecast(removed)
        self.assertEqual(before[:223], without[:223])
        self.assertEqual(before[223][-1], without[223][-1] + 1)
        with self.assertRaisesRegex(ValueError, "futur"):
            calc.Adaptive().receive(delayed[200], rows[220].received)

    def test_reader_reconstructs_both_points_and_intervals_and_detects_tampering(self):
        base = observations(14)
        until = SEED + 14 * timedelta(days=1)
        for scenario in ("main", "sensitivity"):
            for method in ("persistence", "calendar_residual"):
                expected = audit.reference(base, method, scenario, first=SEED, until=until)
                obs = calc.observations(base, scenario)
                actual = forecast(obs, method, 14 * 24)
                for record, prediction in zip(expected, actual, strict=True):
                    cols = ["issue_utc", *audit.FIELDS[7:]]
                    audit.compare({k: record[k] for k in cols},
                                  dict(zip(cols, map(calc.iso, prediction), strict=True)))
                values = dict(record, method=method, scenario=scenario, series="synthétique")
                row = {k: str(v) if v is not None else "" for k, v in values.items()}
                audit.check_row(row, values)
                for field in ("input_utc", "adaptive_receipt_utc", "actual", "point",
                              "baseline_high", "adaptive_high", "scale_mwh", "level_bp"):
                    with self.assertRaisesRegex(ValueError, field):
                        audit.check_row(dict(row, **{field: "2070" if field.endswith("utc") else "1e9"}), values)

    def test_expired_history_missing_day_and_clock_change_replay(self):
        # Gas-day observations on both sides of the backward clock transition.
        first, until = date(2025, 10, 25), date(2025, 10, 28)
        start = first - timedelta(days=64)
        base = []
        for i in range(68):
            if i == 30 or not (slot := row_slots(start + timedelta(days=i), 6, ZONE)):
                continue
            stamps, end = slot
            base.extend((stamp, end, float((17 * i + h) % 97)) for h, stamp in enumerate(stamps))
        for scenario in ("main", "sensitivity"):
            obs = calc.observations(base, scenario)
            actual = calc.forecasts(obs, "calendar_residual", origins(start, until, ZONE), seed=start)
            actual = (r for r in actual if r[0] >= audit.midnight(first))
            expected = audit.reference(base, "calendar_residual", scenario, first, until, start)
            for record, prediction in zip(expected, actual, strict=True):
                columns = ["issue_utc", *audit.FIELDS[7:]]
                audit.compare({k: record[k] for k in columns},
                              dict(zip(columns, map(calc.iso, prediction), strict=True)))

    def test_saved_scale_is_the_one_at_issue_and_feedback_is_bounded(self):
        engine = calc.Adaptive()
        row = calc.observations(observations(1), "main")[0]
        engine.level = 9699
        engine.pending[row.start] = (21., 3., 19., 23.)
        engine.receive(row, row.received)
        self.assertEqual(engine.standardized.at(row.received), [7.])
        self.assertEqual(engine.level, 9700)
        engine.level = 8001
        other = replace(row, start=row.start + HOUR, received=row.received + HOUR)
        engine.pending[other.start] = (1., 3., 0., 2.)
        engine.receive(other, other.received)
        self.assertEqual(engine.level, 8000)

    def test_peak_cutoff_uses_only_received_2024_labels(self):
        t = audit.midnight(SEED)
        base = [(t - 2 * HOUR, t, 3.), (t - HOUR, t, 4.), (t, t + DAY, 500.)]
        self.assertEqual(peak(calc.observations(base, "main")), 3.)
        with self.assertRaises(ValueError):
            peak(calc.observations(base, "sensitivity"))

    def test_window_expiry_and_order_statistics(self):
        t = audit.midnight(SEED)
        window = calc.Rolling(60)
        window.add(t - 60 * DAY, 11)
        window.add(t - 61 * DAY, 10)
        self.assertEqual(window.at(t), [11])
        self.assertEqual(window.at(t + HOUR), [])
        self.assertEqual(calc.upper_quartile(list(range(48))), 35)

        self.assertEqual(calc.upper_quartile(list(range(47)), 10), 10)


class Sources(unittest.TestCase):
    def test_required_members_absence_and_provisional_never_fill(self):
        first = synthetic_row("2026-01-02", "NaTran")
        provisional = synthetic_row("2026-01-02", "Teréga", "Provisoire")
        final = synthetic_row("2026-01-02", "Teréga", hour=8)
        series = "distribution-occitanie"
        panel, stats = imported([first, provisional], SOURCES[1])
        self.assertEqual(stats["excluded_nondefinitive"], 1)
        self.assertFalse(panel[series][0])
        panel, stats = imported([first, provisional, final], SOURCES[1])
        rows, _ = panel[series]
        self.assertEqual(len(rows), 23)
        self.assertTrue(all(value == 2. and stamp.astimezone(ZONE).hour != 8
                            for stamp, _, value in rows))
        self.assertEqual(stats["incomplete_rows"], 1)
        with self.assertRaisesRegex(ValueError, "double"):
            imported([first, final, final], SOURCES[1])

    def test_dst_civil_slots_and_gas_day_boundary(self):
        issued = [t.astimezone(ZONE) for t in origins(START, STOP, ZONE)]
        self.assertEqual(len(issued), 7296)
        for month, day, length in ((3, 29, 23), (10, 25, 25)):
            civil = date(2026, month, day)
            self.assertEqual(sum(t.date() == civil for t in issued), length)
            self.assertIsNone(row_slots(civil, 0, ZONE))
            self.assertIsNone(row_slots(civil - timedelta(days=1), 6, ZONE))
            self.assertIsNotNone(row_slots(civil, 6, ZONE))
        repeated = [t.fold for t in issued if (t.month, t.day, t.hour) == (10, 25, 2)]
        self.assertEqual(repeated, [0, 1])
        panel, _ = imported([synthetic_row("2026-10-31", "NaTran")], SOURCES[0])
        self.assertEqual(len(panel["distribution-natran"][0]), 18)
        previous, _ = row_slots(START - timedelta(days=1), 6, ZONE)
        self.assertEqual(sum(t >= audit.midnight(START) for t in previous), 6)

    def test_bad_file_or_row_is_refused(self):
        first = synthetic_row("2026-01-02", "NaTran")
        for update in ({"date": "2025-12-31"}, {"date": "2026-11-01"},
                       {"date_heure": "2026-01-02T00:00:00"}, {"01_00": "-1"},
                       {"01_00": "nan"}, {"conso_journaliere_mwh_pcs_0degc": "200"}):
            with self.assertRaises(ValueError):
                imported([dict(first, **update)], SOURCES[0])
        with TemporaryDirectory() as root:
            data, proof = Path(root) / "x", Path(root) / "sums"
            data.write_bytes(b"synthetic")
            proof.write_text(sha256(data.read_bytes()).hexdigest() + "  x\n")
            verify(proof, Path(root), ["x"])
            data.write_bytes(b"changed")
            with self.assertRaises(ValueError):
                verify(proof, Path(root), ["x"])


class Score(unittest.TestCase):
    def test_width_and_two_tails_and_missing_hours(self):
        self.assertEqual(calc.interval_score(5., 1., 9.), 8.)
        self.assertEqual(calc.interval_score(10., 1., 9.), 28.)
        self.assertEqual(calc.interval_score(0., 1., 9.), 28.)
        row = dict(actual=10., point=7., baseline_low=1., baseline_high=9.,
                   adaptive_low=1., adaptive_high=10., local_date="synthetic")
        rows = [row, dict(row, actual=None), dict(row, actual=8., local_date="complete")]
        report = calc.summarize(rows, 9.)
        audit.compare(audit.decision(rows, 9.), report)
        self.assertEqual(report["all"]["bias"], -2.)
        self.assertEqual(report["incomplete_days"]["issued"], 2)
        self.assertEqual(report["missing_hours_by_day"], {"synthetic": 1})
        self.assertEqual(report["peaks"]["paired"], 1)
        self.assertFalse(report["pass"])

    def test_coverage_alone_does_not_pass_nor_can_empty_support_win(self):
        good = dict(coverage=.9, width=10., winkler=11.)
        case = dict(paired=7000, labels=7000, baseline=dict(good, coverage=.88, winkler=12.), adaptive=good)
        self.assertEqual(calc.objections(case, case), [])
        for change, message in [({"coverage": .95}, "coverage"), ({"width": 10.501}, "width"),
                                ({"winkler": 11.99}, "winkler")]:
            self.assertIn(message, calc.objections(dict(case, adaptive=dict(good, **change)), case))
        self.assertIn("peak_support", calc.objections(case, dict(case, paired=0)))
        self.assertIn("unpaired", calc.objections(dict(case, labels=7001), case))
        self.assertIn("support", calc.objections(dict(case, paired=0), case))


if __name__ == "__main__":
    unittest.main()
