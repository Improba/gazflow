"""Choisir le recalage D03 lorsqu’une réception utile manque à l’échéance."""

from dataclasses import replace
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "prevoir47"))
from recalage import HOUR, walk as walk47

PLAN_FILE = Path(__file__).with_name("plan.json")
PLAN = json.loads(PLAN_FILE.read_text(encoding="utf-8"))


def late(issue, received, cadence):
    return received is not None and issue - received >= cadence * HOUR


def walk(rows, issues, cadence):
    arrivals = list(rows)
    receipts = {row.start: row.received for row in arrivals}
    for emission in walk47(arrivals, issues, cadence):
        latest_receipt = receipts.get(emission.latest_observed)
        delayed = late(emission.issue, latest_receipt, cadence)
        recalage = emission.predictions["robuste"]
        selected = recalage if delayed else emission.predictions["secours46"]
        predictions = {**emission.predictions, "secours47": recalage, "robuste": selected}
        yield replace(emission, predictions=predictions), latest_receipt, delayed
