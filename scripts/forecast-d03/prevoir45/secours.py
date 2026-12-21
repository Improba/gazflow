"""Prévision causale D03 adaptée à l'âge de la dernière mesure."""

from bisect import insort
from dataclasses import replace
from datetime import timedelta
from math import sqrt
from pathlib import Path
from statistics import median
import sys
from time import perf_counter_ns

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "prevoir42"))
from model import (CALIBRATION, HOUR, REFERENCES, STALENESS, ZONE, Emission,
                   Forecast, Forecaster, Point, Residuals, day_type, valid_observations)
from repli import Selector

DAYS = tuple(timedelta(days=day) for day in range(1, 43))
WINDOW = 168 * HOUR
MIN_ERRORS = 48
BANDS = (4, 24, 48, 168)


def age_band(age):
    return next(bound for bound in BANDS if age <= bound)


class ReserveModel:
    def __init__(self):
        self.observed = {}
        self.stamps = []
        self.pending = {}
        self.completed = {band: {} for band in BANDS}
        self.residuals = {band: Residuals() for band in BANDS}
        self.pooled = Residuals()

    def receive(self, row):
        self.observed[row.start] = row
        insort(self.stamps, row.start)
        saved = self.pending.pop(row.start, None)
        if saved is not None:
            band, proposals, chosen = saved
            errors = {key: abs(point.value - row.value) for key, point in proposals.items()}
            self.completed[band][row.start] = row.received, errors
            self.residuals[band].add(row, chosen)
            self.pooled.add(row, chosen)

    def trim(self, issue):
        cutoff = issue - timedelta(days=51)
        while self.stamps and self.stamps[0] < cutoff:
            del self.observed[self.stamps.pop(0)]
        cutoff = issue - timedelta(days=CALIBRATION.residual_window_days + 1)
        while self.pending and (first := next(iter(self.pending))) < cutoff:
            self.pending.pop(first)

    def analogues(self, issue, local, latest, calendar, age):
        day = local.date()
        category = day_type(day)
        donors = [(past, row) for lag in DAYS if
                  (row := calendar.get((past := day - lag, local.hour))) is not None]
        matched = [row for past, row in donors if day_type(past) == category]
        if len(matched) < 3 and category != "workday":
            matched = [row for past, row in donors if day_type(past) != "workday"]
        if len(matched) < 3:
            matched = [row for _, row in donors]
        if len(matched) < 3:
            return {}
        recent = [self.observed[stamp] for stamp in self.stamps[-8:] if latest.start - stamp <= 24 * HOUR]
        estimates = []
        ramps = []
        used = []
        for donor in matched[:12]:
            shift = issue - donor.start
            # Les créneaux analogues sont antérieurs aux créneaux récents associés.
            differences = []
            used.append(donor.received)
            for row in recent:
                previous = self.observed.get(row.start - shift)
                if previous is not None:
                    differences.append(row.value - previous.value)
                    used.extend((row.received, previous.received))
            correction = median(differences) if len(differences) >= 4 else 0.0
            weight = 48 / max(48, 46 + age)
            estimates.append(max(0.0, donor.value + weight * correction))
            if age <= 4 and (previous := self.observed.get(latest.start - shift)) is not None:
                ramps.append(donor.value - previous.value)
                used.extend((latest.received, previous.received))
        proposals = {"analogue": Point(median(estimates), max(used), "analogue")}
        if len(ramps) >= 3:
            proposals["pente"] = Point(max(0, latest.value + median(ramps)), max(used), "pente")
        return proposals

    def choose(self, issue, band, proposals):
        # L'ordre de repli privilégie l'analogue lorsque la mesure est ancienne.
        preference = (("persistance", "pente", "analogue", "veille", "semaine") if band == 4 else
                      ("analogue", "veille", "semaine", "persistance"))
        preferred = next(key for key in preference if key in proposals)
        recent = {stamp: row for stamp, row in self.completed[band].items() if stamp >= issue - WINDOW}
        self.completed[band] = recent
        common = [(receipt, errors) for receipt, errors in recent.values() if proposals.keys() <= errors.keys()]
        maximum = max(point.latest_input for point in proposals.values())
        if len(common) < MIN_ERRORS or len(proposals) == 1:
            return replace(proposals[preferred], source=preferred, latest_input=maximum)
        losses = {key: sum(errors[key] for _, errors in common) for key in proposals}
        best = min(losses.values())
        weights = ({key: (best / loss) ** 4 for key, loss in losses.items()} if best else
                   {key: float(loss == 0) for key, loss in losses.items()})
        value = sum(point.value * weights[key] for key, point in proposals.items()) / sum(weights.values())
        return Point(value, max(maximum, *(receipt for receipt, _ in common)), "combinaison")

    def forecast(self, issue, local, base, references):
        self.trim(issue)
        latest = base.latest
        if latest is None or issue - latest.start > STALENESS:
            return Forecast(None)
        age = (issue - latest.start) / HOUR
        band = age_band(age)
        proposals = {key: point for key, point in references.items() if point is not None}
        proposals.update(self.analogues(issue, local, latest, base.known_calendar, age))
        if age > 48 and len(proposals) > 1:
            proposals.pop("persistance", None)
        point = self.choose(issue, band, proposals)
        self.pending[issue] = band, proposals, point
        radius, received = self.residuals[band].radius(issue, CALIBRATION)
        if radius is None:
            radius, received = self.pooled.radius(issue, CALIBRATION)
            if radius is None:
                return Forecast(point)
            radius *= sqrt(max(1, age / 48))
        return Forecast(point, max(0, point.value - radius), point.value + radius, received)


def walk(rows, issues):
    """Émettre le secours, le repli 42 et les trois références sur une même horloge."""
    arrivals = iter(valid_observations(rows))
    row = next(arrivals, None)
    base, candidate, old = Forecaster(), ReserveModel(), Selector()
    previous_issue = None
    timings = {}
    for issue in issues:
        if (issue.utcoffset() != timedelta(0) or issue.minute or issue.second or issue.microsecond
                or (previous_issue is not None and issue <= previous_issue)):
            raise ValueError("émissions horaires UTC strictement croissantes requises")
        previous_issue = issue
        started = perf_counter_ns()
        while row is not None and row.received <= issue:
            base.receive(row)
            candidate.receive(row)
            old.receive(row)
            row = next(arrivals, None)
        base.trim(issue)
        local = issue.astimezone(ZONE)
        ingestion = perf_counter_ns() - started
        started = perf_counter_ns()
        references = base.references(local.date(), local.hour)
        predictions = {key: base.interval(key, references[key], issue) for key in REFERENCES}
        base.pending[issue] = references, None
        timings["references"] = perf_counter_ns() - started
        started = perf_counter_ns()
        predictions["robuste"] = candidate.forecast(issue, local, base, references)
        timings["secours"] = perf_counter_ns() - started
        latest = base.latest.start if base.latest is not None else None
        emission = Emission(issue, latest, predictions, dict(timings), ingestion)
        started = perf_counter_ns()
        predictions["repli42"] = old.forecast(emission)
        emission.elapsed_ns["repli42"] = perf_counter_ns() - started
        for pred in predictions.values():
            if ((pred.point is not None and pred.point.latest_input > issue)
                    or (pred.calibration_received is not None and pred.calibration_received > issue)):
                raise RuntimeError("réception postérieure à l'émission")
        yield emission
