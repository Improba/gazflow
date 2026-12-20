"""Experimental D03 point forecast with a short, causal additive level shift."""

from collections.abc import Iterable, Iterator
from datetime import datetime, timedelta, tzinfo
from math import isfinite
from statistics import median

from forecast import HOUR, Estimate, Observation, Prediction, Residuals, Settings


def _validate_time(stamp):
    if stamp.utcoffset() != timedelta(0) or stamp.minute or stamp.second or stamp.microsecond:
        raise ValueError("début de créneau horaire UTC requis")


def _arrivals(observations):
    rows = list(observations)
    starts = set()
    for row in rows:
        _validate_time(row.start)
        if row.received.utcoffset() != timedelta(0) or row.received < row.start + HOUR:
            raise ValueError("réception UTC à partir de la fin de la mesure requise")
        if not isfinite(row.value) or row.value < 0:
            raise ValueError("consommation finie et positive ou nulle requise")
        if row.start in starts:
            raise ValueError("horodatage de mesure dupliqué")
        starts.add(row.start)
    return sorted(rows, key=lambda row: (row.received, row.start))


def _profile(local, calendar, settings):
    matches = []
    for lag in range(1, settings.history_days + 1):
        row = calendar.get((local.date() - timedelta(days=lag), local.hour))
        if row is not None:
            matches.append(row)
    if len(matches) < settings.minimum_same_hour_samples:
        return None
    return Estimate(median(row.value for row in matches), max(row.received for row in matches))


def _adjust(base, issue, shifts, settings):
    # Age is measured from the target hour, even for an observation just received.
    recent = []
    for age in range(1, settings.recent_hour_samples + 1):
        shift = shifts.get(issue - age * HOUR)
        if shift is None:
            continue
        recent.append(shift)
        if len(recent) == settings.minimum_residual_samples:
            change = median(item.value for item in recent)
            latest = max(base.latest_input, *(item.latest_input for item in recent))
            return Estimate(max(0.0, base.value + change), latest)
    return base


def walk_forward(
    observations: Iterable[Observation], issues: Iterable[datetime], zone: tzinfo, settings: Settings,
) -> Iterator[Prediction]:
    """Yield one forecast for [issue, issue + 1h), including explicit abstentions."""
    counts = (
        settings.history_days, settings.minimum_same_hour_samples, settings.recent_hour_samples,
        settings.minimum_residual_samples, settings.residual_window_days,
        settings.minimum_completed_evaluations,
    )
    if any(type(n) is not int or n <= 0 for n in counts) or not 0 < settings.coverage_target < 1:
        raise ValueError("réglages chronologiques ou couverture invalides")
    arrivals = iter(_arrivals(observations))
    row = next(arrivals, None)
    calendar = {}
    pending = {}
    shifts = {}
    errors = Residuals()
    previous = None
    for issue in issues:
        _validate_time(issue)
        if previous is not None and issue <= previous:
            raise ValueError("émissions UTC strictement croissantes requises")
        previous = issue

        while row is not None and row.received <= issue:
            local = row.start.astimezone(zone)
            key = (local.date(), local.hour)
            if key in calendar:
                raise ValueError("heure civile répétée sans stratégie de résolution")
            calendar[key] = row
            pair = pending.pop(row.start, None)
            if pair is not None:
                # The raw profile was frozen at its own issue. Never refit it.
                raw, point = pair
                shifts[row.start] = Estimate(row.value - raw.value, row.received)
                errors.add(row, point)
            row = next(arrivals, None)

        base = _profile(issue.astimezone(zone), calendar, settings)
        if base is None:
            yield Prediction(issue, issue, None, None, None, None)
            continue

        point = _adjust(base, issue, shifts, settings)
        pending[issue] = (base, point)
        radius, receipt = errors.radius(issue, settings)
        yield Prediction(
            issue, issue, point,
            max(0.0, point.value - radius) if radius is not None else None,
            point.value + radius if radius is not None else None,
            receipt,
        )
