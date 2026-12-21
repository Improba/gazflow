"""Secours D03 par exercices causaux de vieillissement des mesures."""

from collections import deque
from dataclasses import replace
from datetime import timedelta
import json
from pathlib import Path
from statistics import median
import sys
from time import perf_counter_ns

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "prevoir45"))
from secours import DAYS, HOUR, REFERENCES, STALENESS, ZONE, ReserveModel
from model import (CALIBRATION, Emission, Forecast, Forecaster, Point, Residuals, anchor,
                   day_type, valid_observations)
from repli import Selector

PLAN_FILE = Path(__file__).with_name("plan.json")
PLAN = json.loads(PLAN_FILE.read_text(encoding="utf-8"))
AGES = tuple(PLAN["ages_exercices_heures"])
WINDOW = timedelta(days=PLAN["fenetre_exercices_jours"])
MIN_ERRORS = PLAN["minimum_erreurs_communes"]
MIN_AGE = PLAN["age_minimum_strict_interruption_heures"]
SETTINGS = replace(CALIBRATION, residual_window_days=WINDOW.days, minimum_completed_evaluations=MIN_ERRORS)


def analogues(issue, local, observed, calendar, latest):
    """Appliquer une borne de créneau à toute mesure du scénario fictif."""
    cutoff = latest.start
    day, hour = local.date(), local.hour
    proposals = {"persistance": anchor(latest, "persistance")}
    week = calendar.get((day - timedelta(days=7), hour))
    if week is not None and week.start <= cutoff:
        proposals["semaine"] = anchor(week, "semaine")
    available = [(day_type(past), row) for lag in DAYS
                 if (row := calendar.get((past := day - lag, hour))) is not None and row.start <= cutoff]
    category = day_type(day)
    donors = [row for kind, row in available if kind == category]
    if len(donors) < 3 and category != "workday":
        donors = [row for kind, row in available if kind != "workday"]
    if len(donors) < 3:
        return proposals
    donors = donors[:PLAN["donneurs_maximum"]]
    proposals["profil"] = Point(median(row.value for row in donors), max(row.received for row in donors), "profil")
    samples = [row for lag in range(PLAN["recalage_paires_maximum"])
               if (row := observed.get(cutoff - lag * HOUR)) is not None]
    transfer, used = [], []
    age = (issue - cutoff) / HOUR
    weight = 0.5 ** (age / PLAN["recalage_demi_vie_heures"])
    for donor in donors:
        shift = issue - donor.start
        pairs = [(row, past) for row in samples if (past := observed.get(row.start - shift)) is not None]
        if len(pairs) >= PLAN["recalage_paires_minimum"]:
            difference = median(row.value - past.value for row, past in pairs)
            transfer.append(max(0.0, donor.value + weight * difference))
            used.append(donor.received)
            used.extend(max(row.received, past.received) for row, past in pairs)
    if len(transfer) >= 3:
        proposals["profil_recale"] = Point(median(transfer), max(used), "profil_recale")
    return proposals


class ShadowModel:
    def __init__(self):
        self.pending = {}
        self.completed = {age: deque() for age in AGES}
        self.residuals = {age: Residuals() for age in AGES}

    def receive(self, observation):
        saved = self.pending.pop(observation.start, None)
        if saved is not None:
            age, proposals, chosen = saved
            errors = {key: abs(value.value - observation.value) for key, value in proposals.items()}
            self.completed[age].append((observation.start, observation.received, errors))
            self.residuals[age].add(observation, chosen)

    def blend(self, issue, age, proposals):
        # Les cibles en retard peuvent parvenir dans le désordre. Chaque entrée
        # ancienne en tête est évacuée, et la fenêtre est contrôlée par cible.
        cutoff = issue - WINDOW
        recent = self.completed[age]
        while recent and recent[0][0] < cutoff:
            recent.popleft()
        shared = [(receipt, errors) for target, receipt, errors in recent
                  if target >= cutoff and proposals.keys() <= errors.keys()]
        if len(proposals) < 2 or len(shared) < MIN_ERRORS:
            return None
        errors = {key: sum(losses[key] for _, losses in shared) for key in proposals}
        best = min(errors.values())
        power = PLAN["erreur_puissance_ponderation"]
        weights = {key: (best / loss) ** power if best else float(loss == 0) for key, loss in errors.items()}
        point = sum(value.value * weights[key] for key, value in proposals.items()) / sum(weights.values())
        receipt = max(max(value.latest_input for value in proposals.values()), max(row[0] for row in shared))
        return Point(point, receipt, f"interruption_{age}h")

    def exercise(self, issue, local, observed, calendar):
        cutoff = issue - WINDOW
        while self.pending and (first := next(iter(self.pending))) < cutoff:
            self.pending.pop(first)
        age = AGES[(issue.toordinal() + issue.hour) % len(AGES)]
        latest = observed.get(issue - age * HOUR)
        if latest is not None:
            proposals = analogues(issue, local, observed, calendar, latest)
            adopted = self.blend(issue, age, proposals)
            if adopted is None:
                adopted = next(proposals[key] for key in ("profil_recale", "profil", "semaine", "persistance")
                               if key in proposals)
            self.pending[issue] = age, proposals, adopted

    def forecast(self, issue, local, status, observed, calendar, old, cadence):
        self.exercise(issue, local, observed, calendar)
        if status is None or issue - status.start > STALENESS or issue - status.start <= MIN_AGE * HOUR:
            return old
        if issue - status.received < cadence * HOUR:
            return old
        age = min(AGES, key=lambda group: abs(issue - status.start - group * HOUR))
        proposals = analogues(issue, local, observed, calendar, status)
        point = self.blend(issue, age, proposals)
        if point is None:
            return old
        radius, received = self.residuals[age].radius(issue, SETTINGS)
        if old.high is not None:
            old_radius = old.high - old.point.value
            if radius is None or old_radius > radius:
                radius, received = old_radius, old.calibration_received
        if radius is None:
            return Forecast(point)
        return Forecast(point, max(0, point.value - radius), point.value + radius, received)


def walk(rows, issues, cadence):
    """Émettre sur la grille sans rendre utilisables les cibles supprimées ou tardives."""
    arrivals = iter(valid_observations(rows))
    row = next(arrivals, None)
    base, repli42, secours45, secours46 = Forecaster(), Selector(), ReserveModel(), ShadowModel()
    previous_issue = None
    if cadence not in PLAN["cadences_reception_heures"].values():
        raise ValueError("cadence de réception inconnue")
    for issue in issues:
        if (issue.utcoffset() != timedelta(0) or issue.minute or issue.second or issue.microsecond
                or (previous_issue is not None and issue <= previous_issue)):
            raise ValueError("émissions horaires UTC strictement croissantes requises")
        previous_issue = issue
        started = perf_counter_ns()
        while row is not None and row.received <= issue:
            base.receive(row)
            repli42.receive(row)
            secours45.receive(row)
            secours46.receive(row)
            row = next(arrivals, None)
        base.trim(issue)
        local = issue.astimezone(ZONE)
        ingestion = perf_counter_ns() - started
        timings = {}
        started = perf_counter_ns()
        references = base.references(local.date(), local.hour)
        predictions = {key: base.interval(key, references[key], issue) for key in REFERENCES}
        base.pending[issue] = references, None
        timings["references"] = perf_counter_ns() - started
        latest = base.latest.start if base.latest is not None else None
        emission = Emission(issue, latest, predictions, timings, ingestion)
        started = perf_counter_ns()
        predictions["repli42"] = repli42.forecast(emission)
        timings["repli42"] = perf_counter_ns() - started
        started = perf_counter_ns()
        predictions["secours45"] = secours45.forecast(issue, local, base, references)
        timings["secours45"] = perf_counter_ns() - started
        started = perf_counter_ns()
        predictions["robuste"] = secours46.forecast(issue, local, base.latest, secours45.observed,
                                                  base.known_calendar, predictions["secours45"], cadence)
        timings["secours46_increment"] = perf_counter_ns() - started
        for pred in predictions.values():
            if ((pred.point is not None and pred.point.latest_input > issue)
                    or (pred.calibration_received is not None and pred.calibration_received > issue)):
                raise RuntimeError("réception postérieure à l'émission")
        yield emission
