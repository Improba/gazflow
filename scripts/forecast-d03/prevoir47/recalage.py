"""Recentrer un profil horaire sur 24 heures de consommations reçues."""

from dataclasses import replace
from datetime import timedelta
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter_ns

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "prevoir46"))
from interruption import DAYS, HOUR, STALENESS, ZONE, walk as walk46
from model import CALIBRATION, Forecast, Forecaster, Point, Residuals, day_type, valid_observations
from secours import BANDS, age_band

PLAN_FILE = Path(__file__).with_name("plan.json")
PLAN = json.loads(PLAN_FILE.read_text(encoding="utf-8"))
CONFIG = PLAN["recalage"]
MAX_LAG = (DAYS[-1].days + STALENESS.days + 2) * 24


def recenter(issue, latest, observations, calendar):
    local = issue.astimezone(ZONE)
    kind = day_type(local.date())
    age = (issue - latest.start) / HOUR
    samples = [
        row for lag in range(CONFIG["fenetre_heures"])
        if (row := observations.get(latest.start - lag * HOUR)) is not None
    ]
    if len(samples) < CONFIG["minimum_paires"]:
        return None
    factor = 0.5 ** ((age - CONFIG["age_activation_strict_heures"]) / CONFIG["demi_vie_heures"])
    donors = []
    for lag in DAYS:
        date = local.date() - lag
        category = day_type(date)
        if category != kind and (kind == "workday" or category == "workday"):
            continue
        donor = calendar.get((date, local.hour))
        if donor is None:
            continue
        shift = issue - donor.start
        pairs = [(row, past) for row in samples
                 if (past := observations.get(row.start - shift)) is not None]
        if len(pairs) < CONFIG["minimum_paires"]:
            continue
        offset = median(now.value - past.value for now, past in pairs)
        estimate = max(0, donor.value + factor * offset)
        last_receipt = max(donor.received, *(max(now.received, past.received) for now, past in pairs))
        donors.append((category, estimate, last_receipt))
        if sum(entry[0] == kind for entry in donors) == CONFIG["maximum_donneurs"]:
            break
    matching = [entry for entry in donors if entry[0] == kind]
    if len(matching) < CONFIG["minimum_donneurs"] and kind != "workday":
        matching = donors
    if len(matching) < CONFIG["minimum_donneurs"]:
        return None
    selected = matching[:CONFIG["maximum_donneurs"]]
    return Point(median(entry[1] for entry in selected), max(entry[2] for entry in selected), "recalage_24h")


class Adaptation:
    def __init__(self):
        self.by_start = {}
        self.base = Forecaster()
        self.pending = {}
        self.errors = {age: Residuals() for age in BANDS}

    def receive(self, observation):
        self.by_start[observation.start] = observation
        self.base.receive(observation)
        saved = self.pending.pop(observation.start, None)
        if saved is not None:
            age, point = saved
            self.errors[age].add(observation, point)

    def advance(self, issue):
        expired = issue - MAX_LAG * HOUR
        self.by_start.pop(expired, None)
        cutoff = issue - timedelta(days=CALIBRATION.residual_window_days + 1)
        while self.pending and (first := next(iter(self.pending))) < cutoff:
            del self.pending[first]

    def forecast(self, issue, previous):
        latest = self.base.latest
        if latest is None or issue - latest.start > STALENESS:
            return previous
        age = (issue - latest.start) / HOUR
        if age <= CONFIG["age_activation_strict_heures"]:
            return previous
        point = recenter(issue, latest, self.by_start, self.base.known_calendar)
        if point is None:
            return previous
        group = age_band(age)
        self.pending[issue] = group, point
        radius, received = self.errors[group].radius(issue, CALIBRATION)
        if radius is not None:
            return Forecast(point, max(0, point.value - radius), point.value + radius, received)
        if previous.low is None:
            return Forecast(point)
        return Forecast(point, min(point.value, previous.low), max(point.value, previous.high),
                        previous.calibration_received)


def walk(rows, issues, cadence):
    arrivals = valid_observations(rows)
    available = iter(arrivals)
    waiting = next(available, None)
    model = Adaptation()
    for previous in walk46(arrivals, issues, cadence):
        issue = previous.issue
        started = perf_counter_ns()
        while waiting is not None and waiting.received <= issue:
            model.receive(waiting)
            waiting = next(available, None)
        model.advance(issue)
        ingestion = perf_counter_ns() - started
        started = perf_counter_ns()
        forecast46 = previous.predictions["robuste"]
        forecast47 = model.forecast(issue, forecast46)
        if ((forecast47.point is not None and forecast47.point.latest_input > issue)
                or (forecast47.calibration_received is not None and forecast47.calibration_received > issue)):
            raise RuntimeError("réception postérieure à l’émission")
        predictions = {**previous.predictions, "secours46": forecast46, "robuste": forecast47}
        timings = {**previous.elapsed_ns, "secours47_increment": perf_counter_ns() - started}
        yield replace(previous, predictions=predictions, elapsed_ns=timings,
                      ingestion_ns=previous.ingestion_ns + ingestion)
