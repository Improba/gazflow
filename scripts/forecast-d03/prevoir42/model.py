"""Prévision horaire causale et références, bibliothèque standard."""

from bisect import insort
from dataclasses import dataclass
from datetime import datetime, timedelta
from math import isfinite
from pathlib import Path
from statistics import median
from time import perf_counter_ns
from zoneinfo import ZoneInfo
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from forecast import HOUR, Observation, Residuals, Settings, day_type

ZONE = ZoneInfo("Europe/Paris")
REFERENCES = ("persistance", "veille", "semaine")
METHODS = (*REFERENCES, "robuste")
HISTORY_DAYS = 42
STALENESS = timedelta(days=7)
CALIBRATION = Settings(HISTORY_DAYS, 4, 8, 4, 0.90, 28, 48)


@dataclass(frozen=True)
class Point:
    value: float
    latest_input: datetime
    source: str


@dataclass(frozen=True)
class Forecast:
    point: Point | None
    low: float | None = None
    high: float | None = None
    calibration_received: datetime | None = None


@dataclass(frozen=True)
class Emission:
    issue: datetime
    latest_observed: datetime | None
    predictions: dict[str, Forecast]
    elapsed_ns: dict[str, int]
    ingestion_ns: int


def anchor(row, source):
    return Point(row.value, row.received, source) if row is not None else None


def valid_observations(observations):
    arrivals = list(observations)
    seen = set()
    for row in arrivals:
        if row.start.utcoffset() != timedelta(0) or row.received.utcoffset() != timedelta(0):
            raise ValueError("la mesure et la réception doivent être horodatées en UTC")
        if row.start.minute or row.start.second or row.start.microsecond:
            raise ValueError("le début du créneau doit être une heure entière")
        if row.received < row.start + HOUR:
            raise ValueError("réception antérieure à la fin du créneau")
        if not isfinite(row.value) or row.value < 0:
            raise ValueError("consommation finie et positive ou nulle requise")
        if row.start in seen:
            raise ValueError("créneau de mesure dupliqué")
        seen.add(row.start)
    return sorted(arrivals, key=lambda row: (row.received, row.start))


class Forecaster:
    """Les seules valeurs accessibles ici sont celles dont la réception a eu lieu."""

    def __init__(self):
        self.known_calendar = {}
        self.latest = None
        self.pending = {}
        self.residuals = {method: Residuals() for method in METHODS}
        self.recent = []

    def receive(self, row):
        if self.latest is None or self.latest.start < row.start:
            self.latest = row
        local = row.start.astimezone(ZONE)
        if local.replace(fold=0).utcoffset() == local.replace(fold=1).utcoffset():
            self.known_calendar[local.date(), local.hour] = row
        predictions, profile = self.pending.pop(row.start, ({}, None))
        for method, point in predictions.items():
            if point is not None:
                self.residuals[method].add(row, point)
        if profile is not None:
            insort(self.recent, (row.start, row.value - profile.value, row.received))

    def references(self, day, hour):
        return {
            "persistance": anchor(self.latest, "derniere_mesure"),
            "veille": anchor(self.known_calendar.get((day - timedelta(days=1), hour)), "veille"),
            "semaine": anchor(self.known_calendar.get((day - timedelta(days=7), hour)), "semaine"),
        }

    def robust(self, issue, day, hour):
        if self.latest is None or issue - self.latest.start > STALENESS:
            return None, None
        category = day_type(day)
        history = []
        for lag in range(1, HISTORY_DAYS + 1):
            past = day - timedelta(days=lag)
            row = self.known_calendar.get((past, hour))
            if row is not None:
                history.append((day_type(past), row))
        matched = [row for kind, row in history if kind == category]
        if len(matched) < 4 and category != "workday":
            matched = [row for kind, row in history if kind != "workday"]
        if len(matched) < 4:
            matched = [row for _, row in history]
        if len(matched) < 4:
            fallback = anchor(self.latest, "repli_persistance") if issue - self.latest.start <= 24 * HOUR else None
            return fallback, None
        profile = Point(median(row.value for row in matched[:12]),
                        max(row.received for row in matched[:12]), "profil")
        samples = self.recent[-8:]
        if len(samples) < 4 or samples[-1][0] - samples[0][0] > 24 * HOUR:
            return profile, profile
        age_hours = (issue - samples[-1][0]) / HOUR
        if age_hours > 96:
            return profile, profile
        weight = 0.5 ** (max(0, age_hours - 4) / 48)
        correction = median(sample[1] for sample in samples)
        cap = 0.35 * profile.value
        adjustment = weight * min(cap, max(-cap, correction))
        latest = max(profile.latest_input, *(sample[2] for sample in samples))
        return Point(max(0.0, profile.value + adjustment), latest, "profil_corrige"), profile

    def interval(self, method, point, issue):
        if point is None:
            return Forecast(None)
        radius, received = self.residuals[method].radius(issue, CALIBRATION)
        if radius is None:
            return Forecast(point)
        return Forecast(point, max(0.0, point.value - radius), point.value + radius, received)

    def trim(self, issue):
        # Les cibles non reçues restent en attente jusqu'au terme de toute fenêtre utile.
        cutoff = issue - timedelta(days=CALIBRATION.residual_window_days + 1)
        while self.pending and (first := next(iter(self.pending))) < cutoff:
            self.pending.pop(first)
        if len(self.recent) > 24:
            del self.recent[:-24]


def forecast(observations, issues):
    """Traiter les réceptions, émettre, puis laisser l'appelant joindre les cibles."""
    arrivals = iter(valid_observations(observations))
    next_row = next(arrivals, None)
    model = Forecaster()
    previous_issue = None
    for issue in issues:
        if (issue.utcoffset() != timedelta(0) or issue.minute or issue.second or issue.microsecond
                or (previous_issue is not None and issue <= previous_issue)):
            raise ValueError("émissions horaires UTC strictement croissantes requises")
        previous_issue = issue
        started = perf_counter_ns()
        while next_row is not None and next_row.received <= issue:
            model.receive(next_row)
            next_row = next(arrivals, None)
        model.trim(issue)
        local = issue.astimezone(ZONE)
        day, hour = local.date(), local.hour
        ingestion_ns = perf_counter_ns() - started
        started = perf_counter_ns()
        points = model.references(day, hour)
        predictions = {method: model.interval(method, point, issue) for method, point in points.items()}
        references_ns = perf_counter_ns() - started
        started = perf_counter_ns()
        points["robuste"], profile = model.robust(issue, day, hour)
        predictions["robuste"] = model.interval("robuste", points["robuste"], issue)
        robust_ns = perf_counter_ns() - started
        model.pending[issue] = points, profile
        for prediction in predictions.values():
            if prediction.point is not None and prediction.point.latest_input > issue:
                raise RuntimeError("réception d'une entrée postérieure à l'émission")
            if prediction.calibration_received is not None and prediction.calibration_received > issue:
                raise RuntimeError("réception d'un résidu postérieure à l'émission")
        yield Emission(issue, model.latest.start if model.latest is not None else None,
                       predictions, {"references": references_ns, "robuste": robust_ns}, ingestion_ns)
