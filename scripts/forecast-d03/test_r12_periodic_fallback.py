"""R12 fallback through the existing D03 evaluator, with synthetic demand only."""

import csv
from datetime import date, timedelta
from io import StringIO
import json
from math import sin, tau
from pathlib import Path
import unittest
from zoneinfo import ZoneInfo

from evaluate import evaluate_series, observations, origins
from forecast import Settings, walk_forward


ZONE = ZoneInfo("Europe/Paris")
START = date(2024, 12, 1)
SELECTION = date(2024, 12, 15)
HOLDOUT = date(2025, 1, 1)
END = date(2025, 1, 8)
ATYPICAL = date(2025, 1, 1)
SOURCE_PLAN = Path(__file__).resolve().parents[2] / "docs/testing/forecast-d03/evaluation-plan.json"


def dataset(atypical):
    for index, issue in enumerate(origins(START, END, ZONE)):
        value = 8.0 + 2.0 * sin(((60 * index + 173) % 1440) * tau / 1440)
        if atypical and issue.astimezone(ZONE).date() == ATYPICAL:
            value += 2.0
        local_day = issue.astimezone(ZONE).date()
        row_end = next(origins(local_day + timedelta(days=1), local_day + timedelta(days=2), ZONE))
        yield issue, row_end, value


class R12PeriodicFallback(unittest.TestCase):
    def test_existing_d03_evaluator_on_periodic_targets_and_one_atypical_day(self):
        plan = json.loads(SOURCE_PLAN.read_text(encoding="utf-8"))
        plan.update(
            data_start=START.isoformat(),
            selection=[SELECTION.isoformat(), HOLDOUT.isoformat()],
            holdout=[HOLDOUT.isoformat(), END.isoformat()],
            atypical_holdout_days=[ATYPICAL.isoformat()],
        )
        clean, atypical = list(dataset(False)), list(dataset(True))
        result = evaluate_series("synthetic", clean, plan, ZONE, "main", csv.writer(StringIO()))
        stress = evaluate_series("synthetic", atypical, plan, ZONE, "main", csv.writer(StringIO()))
        self.assertEqual(result["selection_choice"], "same_hour")
        self.assertEqual(result["selection_best_reference"], stress["selection_best_reference"])
        self.assertEqual(result["metrics"]["selection"], stress["metrics"]["selection"])
        clean_daily = result["metrics"]["holdout"]["paired"]["same_hour"]
        clean_week = result["metrics"]["holdout"]["paired"]["previous_week"]
        self.assertEqual(clean_daily["n"], 168)
        self.assertEqual((clean_daily["mae"], clean_week["mae"]), (0.0, 0.0))
        self.assertEqual((clean_daily["coverage"], clean_daily["width"]), (1.0, 0.0))
        stress_on_atypical = stress["metrics"]["holdout_atypical"]["paired"]["same_hour"]
        self.assertEqual(
            (stress_on_atypical["n"], stress_on_atypical["mae"], stress_on_atypical["bias"]),
            (24, 2.0, -2.0),
        )
        settings = Settings(
            **{name: plan["calendar_residual"][name] for name in (
                "history_days", "minimum_same_hour_samples", "recent_hour_samples",
                "minimum_residual_samples",
            )},
            **plan["intervals"],
        )
        cutoff = next(origins(HOLDOUT, END, ZONE))
        prefix = [issue for issue in origins(START, END, ZONE) if issue <= cutoff]
        before = list(walk_forward(observations(clean, "main"), prefix, ZONE, settings))
        after = list(walk_forward(observations(atypical, "main"), prefix, ZONE, settings))
        self.assertEqual(before, after)
        print(json.dumps({
            "section": "d03",
            "units": "kg/s",
            "selection_choice": result["selection_choice"],
            "clean_holdout": result["metrics"]["holdout"]["paired"],
            "atypical_peak_threshold": stress["peak_threshold_mwh"],
            "atypical_holdout": stress["metrics"]["holdout"]["paired"],
            "atypical_peaks": stress["metrics"]["holdout_peaks"]["paired"],
            "atypical_day": stress["metrics"]["holdout_atypical"]["paired"],
            "prefix_unchanged": len(prefix),
        }, sort_keys=True))
