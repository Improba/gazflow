"""One-hour demand predictions from an as-of view, with no external dependencies."""
from bisect import bisect_left, insort
from dataclasses import dataclass
from datetime import datetime, timedelta
from heapq import heappop, heappush
from math import ceil, isfinite
from statistics import median

HOUR = timedelta(hours=1)
METHODS = ("persistence", "same_hour", "previous_week", "calendar_residual")
FIXED_HOLIDAYS = {(1, 1), (5, 1), (5, 8), (7, 14), (8, 15), (11, 1), (11, 11), (12, 25)}


@dataclass(frozen=True)
class Observation:
    start: datetime
    received: datetime
    value: float


@dataclass(frozen=True)
class Estimate:
    value: float
    latest_input: datetime


@dataclass(frozen=True)
class Prediction:
    issue: datetime
    target: datetime
    estimate: Estimate | None
    low: float | None
    high: float | None
    last_calibration_receipt: datetime | None


@dataclass(frozen=True)
class Settings:
    history_days: int
    minimum_same_hour_samples: int
    recent_hour_samples: int
    minimum_residual_samples: int
    coverage_target: float
    residual_window_days: int
    minimum_completed_evaluations: int


def day_type(day):
    if (day.month, day.day) in FIXED_HOLIDAYS:
        return "fixed_public_holiday"
    return "weekend" if day.weekday() >= 5 else "workday"


class Residuals:
    """Chronologically visible absolute errors with a sliding target-time window."""

    def __init__(self):
        self.by_error = []
        self.by_target = []
        self.by_receipt = []
        self.active = set()

    def add(self, observation, estimate):
        error = abs(observation.value - estimate.value)
        stamp = observation.start
        insort(self.by_error, (error, stamp))
        heappush(self.by_target, (stamp, error))
        heappush(self.by_receipt, (-observation.received.timestamp(), stamp, observation.received))
        self.active.add(stamp)

    def radius(self, issue, settings):
        cutoff = issue - timedelta(days=settings.residual_window_days)
        while self.by_target and self.by_target[0][0] < cutoff:
            stamp, error = heappop(self.by_target)
            self.active.remove(stamp)
            self.by_error.pop(bisect_left(self.by_error, (error, stamp)))
        while self.by_receipt and self.by_receipt[0][1] not in self.active:
            heappop(self.by_receipt)
        n = len(self.by_error)
        rank = ceil((n + 1) * settings.coverage_target)
        if n < settings.minimum_completed_evaluations or rank > n:
            return None, None
        return self.by_error[rank - 1][0], self.by_receipt[0][2]


def walk_forward(observations, issues, zone, settings):
    """Emit every scheduled prediction before any target is joined for scoring."""
    arrivals = list(observations)
    for row in arrivals:
        if row.start.utcoffset() != timedelta(0) or row.received.utcoffset() != timedelta(0):
            raise ValueError("instants de mesure et réception UTC munis d’un fuseau requis")
        if row.received < row.start + HOUR:
            raise ValueError("réception antérieure à la fin de la mesure")
        if not isfinite(row.value) or row.value < 0:
            raise ValueError("consommation finie et positive ou nulle requise")
    if len({row.start for row in arrivals}) != len(arrivals):
        raise ValueError("horodatage de mesure dupliqué")
    arrivals.sort(key=lambda row: (row.received, row.start))
    if min(settings.history_days, settings.minimum_same_hour_samples, settings.recent_hour_samples,
           settings.minimum_residual_samples, settings.residual_window_days,
           settings.minimum_completed_evaluations) <= 0 or not 0 < settings.coverage_target < 1:
        raise ValueError("réglages chronologiques ou couverture invalides")

    known_calendar = {}
    known_by_time = {}
    known_times = []
    predicted = {}
    raw_calendar = {}
    errors = {method: Residuals() for method in METHODS}
    seen = 0
    previous_issue = None

    for issue in issues:
        if issue.utcoffset() != timedelta(0) or (previous_issue is not None and issue <= previous_issue):
            raise ValueError("émissions UTC strictement croissantes requises")
        previous_issue = issue
        while seen < len(arrivals) and arrivals[seen].received <= issue:
            row = arrivals[seen]
            seen += 1
            local = row.start.astimezone(zone)
            key = (local.date(), local.hour)
            if key in known_calendar:
                raise ValueError("heure civile répétée sans stratégie de résolution dans les entrées")
            known_calendar[key] = row
            known_by_time[row.start] = row
            insort(known_times, row.start)
            for method, estimate in predicted.pop(row.start, {}).items():
                if estimate is not None:
                    errors[method].add(row, estimate)

        local = issue.astimezone(zone)
        day = local.date()
        hour = local.hour
        last = known_by_time[known_times[-1]] if known_times else None
        seasonal = [known_calendar.get((day - timedelta(days=lag), hour)) for lag in (1, 7)]
        references = (last, *seasonal)
        estimates = {
            method: Estimate(row.value, row.received) if row is not None else None
            for method, row in zip(METHODS[:3], references, strict=True)
        }

        kind = day_type(day)
        history = []
        for lag in range(1, settings.history_days + 1):
            predecessor = day - timedelta(days=lag)
            row = known_calendar.get((predecessor, hour))
            if row is not None:
                history.append((day_type(predecessor), row))
        matching = [row for category, row in history if category == kind]
        if len(matching) < settings.minimum_same_hour_samples and kind != "workday":
            matching = [row for category, row in history if category != "workday"]
        if len(matching) < settings.minimum_same_hour_samples:
            matching = [row for _, row in history]
        candidate = None
        if len(matching) >= settings.minimum_same_hour_samples:
            base = median(row.value for row in matching)
            latest = max(row.received for row in matching)
            raw_calendar[issue] = Estimate(base, latest)
            residuals = [(known_by_time[stamp], raw_calendar[stamp])
                         for stamp in known_times[-settings.recent_hour_samples:] if stamp in raw_calendar]
            if len(residuals) >= settings.minimum_residual_samples:
                base += median(row.value - old.value for row, old in residuals)
                latest = max(latest, *(max(row.received, old.latest_input) for row, old in residuals))
            candidate = Estimate(max(0.0, base), latest)
        estimates["calendar_residual"] = candidate
        predicted[issue] = estimates

        period = {}
        for method in METHODS:
            estimate = estimates[method]
            radius, last_receipt = errors[method].radius(issue, settings) if estimate is not None else (None, None)
            period[method] = Prediction(
                issue=issue, target=issue, estimate=estimate,
                low=max(0.0, estimate.value - radius) if radius is not None else None,
                high=estimate.value + radius if radius is not None else None,
                last_calibration_receipt=last_receipt,
            )
        yield period
