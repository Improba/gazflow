"""Separation of calibration and accepted 24-hour observations."""
from copy import deepcopy
import unittest

from check_active_day import ACTIVE, VARIANTS
from check_calibrated import checked_rows
from test_active_day import complete


def cases():
    rows = []
    for n, names in ACTIVE.items():
        for variant in VARIANTS:
            active = list(names[1:] if n == 11 and variant == "outage" else names)
            group = "outage" if variant == "outage" else "service"
            cid = "135-1" if n == 135 else f"{n}-{group}-1"
            rows.append(dict(complete(), size=n, variant=variant, active=active, candidate_id=cid,
                             settings={"factor": 1.}, anchor_bar=[60.,60.,60.,60.],
                             stamp=dict(network_sha256=str(n), boundaries_sha256=variant)))
    return rows


class Calibrated(unittest.TestCase):
    def test_partial_run_requires_explicit_scope(self):
        rows = cases()
        self.assertEqual(len(checked_rows(rows)), 9)
        self.assertEqual(len(checked_rows(rows[:6], "pair")), 6)
        self.assertEqual(len(checked_rows(rows[6:], "135")), 3)
        with self.assertRaises(ValueError):
            checked_rows(rows[:6])

    def test_reject_bypassed_active_group_and_unknown_setting(self):
        for changed in [dict(active=[]), dict(active=["CS02_N04_N05"]), dict(candidate_id=""),
                        dict(candidate_id=12), dict(candidate_id="11-outage-1"),
                        dict(candidate_id="11-service-2"), dict(settings={"factor": 0.9}),
                        dict(anchor_bar=[60., 60., 60., 61.])]:
            rows = deepcopy(cases())
            rows[0].update(changed)
            with self.assertRaises(ValueError):
                checked_rows(rows)

    def test_strict_screen_rejects_reversal_and_operation_on_a_limit(self):
        from screen import ranking
        normal = dict(mode="compression", equation="setpoint", inlet=63., outlet=62.,
                      surge=100., choke=200., power=1.e6)
        row = dict(size=40, outage=False, points=[dict(issues={}, pressure=["p", 123.],
            machines={"compressorStation_4": normal})], **{"pass": True})
        self.assertEqual(ranking(row), (123., 100.))
        for change in (dict(inlet=-63.), dict(equation="surge"), dict(power=0.), dict(choke=-1.)):
            changed = deepcopy(row)
            changed["points"][0]["machines"]["compressorStation_4"].update(change)
            self.assertIsNone(ranking(changed))

    def test_requires_increasing_support_and_all_demand_levels(self):
        from pressure_screen import best_controls
        names = ["CS01_entry03_N01", "CS02_N04_N05"]
        normal = dict(mode="compression", equation="setpoint", inlet=63., outlet=62.,
                      surge=100., choke=200., power=1.e6)
        row = dict(size=11, index=9, outage=False, settings={"pressure_bar": 60},
                   points=[dict(issues={}, ok=True, pressure=["p", 123.], percent=i, bar=60+i,
                                machines={name: normal for name in names}) for i in [-1, 0, 1, 3]],
                   **{"pass": True})
        self.assertEqual(best_controls(row)["pressures"], (59, 60, 61, 63))
        row["points"][-1]["bar"] = 60.5
        self.assertIsNone(best_controls(row))
        row["points"].pop()
        with self.assertRaises(ValueError):
            best_controls(row)

    def test_refuses_missing_or_duplicated_pressure_trials(self):
        from pressure_screen import validate_trials
        machine = dict(mode="compression", equation="setpoint", inlet=63., outlet=62.,
                       surge=100., choke=200., power=1.e6)
        row = dict(size=11, index=9, outage=True, settings={"pressure_bar": 69.5},
                   points=[dict(issues={}, ok=True, pressure=["p", 123.], percent=i, bar=p,
                                machines={"CS02_N04_N05": machine})
                           for i, bars in [(0, [69.5]), (-1, [68 + j/4 for j in range(7)]),
                                           (1, [69.5, 69.75])] for p in bars],
                   **{"pass": True})
        validate_trials(row)
        for points in (row["points"][:-1], row["points"] + [row["points"][-1]],
                       list(reversed(row["points"]))):
            with self.assertRaises(ValueError):
                validate_trials(dict(row, points=points))
        refused = dict(row, points=[dict(ok=False, bar=69.5, percent=0)], **{"pass": False})
        validate_trials(refused)
        refused["points"].append(row["points"][1])
        with self.assertRaises(ValueError):
            validate_trials(refused)
