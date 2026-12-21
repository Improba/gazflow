#!/usr/bin/env python3
"""Sélection causale des références et seconde réserve ODRÉ de décembre 2022."""

import argparse
from collections import Counter
from dataclasses import replace
from datetime import datetime, date, timedelta
from gzip import GzipFile
from io import TextIOWrapper
import json
from pathlib import Path
import sys
from time import perf_counter_ns

from campaign import (HERE, SCENARIOS, PLAN as MAIN_PLAN, digest, json_line, load_part, origins,
                      percentile, read_manifest, rejections, select_reference, serial, summarize)
from cli import history
from model import (CALIBRATION, HOUR, REFERENCES, STALENESS, ZONE, Forecast, Observation, Residuals, forecast,
                   valid_observations)

PLAN_FILE = HERE / "repli-plan.json"
PLAN = json.loads(PLAN_FILE.read_text(encoding="utf-8"))
START, END = map(date.fromisoformat, PLAN["reserve"])
WARMUP = date.fromisoformat(PLAN["amorce"])
SELECTION = date.fromisoformat(PLAN["selection_de_la_reference"])
CUT = next(origins(START, END, ZONE))
LOSSES = tuple(tuple(map(datetime.fromisoformat, dates)) for dates in PLAN["pertes_utc"])
ATYPICAL = set(map(date.fromisoformat, PLAN["jours_atypiques"]))
WINDOW = PLAN["fenetre_erreurs_heures"] * HOUR
MINIMUM = PLAN["minimum_erreurs_communes"]
STALE_PERSISTENCE = PLAN["exclure_persistance_apres_heures_si_alternative"] * HOUR


class Selector:
    def __init__(self):
        self.pending = {}
        self.completed = {}
        self.calibration = Residuals()

    def receive(self, row):
        saved = self.pending.pop(row.start, None)
        if saved is not None:
            references, chosen = saved
            errors = {method: abs(point.value - row.value) for method, point in references.items()}
            self.completed[row.start] = row.received, errors
            if chosen is not None:
                self.calibration.add(row, chosen)

    def forecast(self, emission):
        issue = emission.issue
        references = {method: emission.predictions[method].point for method in REFERENCES
                      if emission.predictions[method].point is not None}
        eligible = list(references)
        if emission.latest_observed is None or issue - emission.latest_observed > STALENESS:
            eligible.clear()
        elif issue - emission.latest_observed > STALE_PERSISTENCE and len(eligible) > 1:
            eligible.remove("persistance")
        self.completed = {stamp: losses for stamp, losses in self.completed.items() if stamp >= issue - WINDOW}
        chosen = None
        if eligible:
            common = [(receipt, losses) for receipt, losses in self.completed.values()
                      if all(key in losses for key in eligible)]
            method = eligible[0]
            latest = max(point.latest_input for point in references.values())
            if len(eligible) > 1 and len(common) >= MINIMUM:
                method = min(eligible, key=lambda key: sum(losses[key] for _, losses in common))
                latest = max(latest, *(receipt for receipt, _ in common))
            chosen = replace(references[method], source=method, latest_input=latest)
        self.pending[issue] = references, chosen
        cutoff = issue - (CALIBRATION.residual_window_days + 1) * timedelta(days=1)
        while self.pending and (first := next(iter(self.pending))) < cutoff:
            self.pending.pop(first)
        if chosen is None:
            return Forecast(None)
        radius, received = self.calibration.radius(issue, CALIBRATION)
        if radius is None:
            return Forecast(chosen)
        return Forecast(chosen, max(0, chosen.value - radius), chosen.value + radius, received)


def walk(rows, schedule):
    rows = valid_observations(rows)
    arrivals = iter(rows)
    next_row = next(arrivals, None)
    policy = Selector()
    for emission in forecast(rows, schedule):
        started = perf_counter_ns()
        while next_row is not None and next_row.received <= emission.issue:
            policy.receive(next_row)
            next_row = next(arrivals, None)
        selected = policy.forecast(emission)
        if selected.point is not None and selected.point.latest_input > emission.issue:
            raise RuntimeError("réception d'une entrée de sélection postérieure à l'émission")
        if selected.calibration_received is not None and selected.calibration_received > emission.issue:
            raise RuntimeError("réception d'un résidu de repli postérieure à l'émission")
        latency = perf_counter_ns() - started
        # Le champ interne « robuste » désigne le candidat commun aux fonctions de score.
        published = replace(emission, predictions={**emission.predictions, "robuste": selected},
                            elapsed_ns={**emission.elapsed_ns, "repli": latency})
        yield published


def report_line(emission):
    fields = serial(emission)
    fields["repli"] = fields.pop("robuste")
    return fields


def make_observations(base, delayed, outages):
    return [Observation(stamp, (row_end + timedelta(days=1) if delayed else stamp + 2 * HOUR), value)
            for stamp, row_end, value in base
            if not outages or not any(start <= stamp < stop for start, stop in LOSSES)]


def scores_by_case(base, delayed, outages, journal, case):
    rows = make_observations(base, delayed, outages)
    actuals = {stamp: value for stamp, _, value in base}
    received = {row.start: row.received for row in rows}
    threshold = percentile([row.value for row in rows if row.received <= CUT
                            and row.start.astimezone(ZONE).year == PLAN["annee_du_seuil_de_pointe"]],
                           MAIN_PLAN["pointe_centile"])
    cohorts = {key: [] for key in ("selection", "reserve", "pointes", "atypiques", "pertes", "reprise", "jours_incomplets")}
    for emission in walk(rows, origins(WARMUP, END, ZONE)):
        stamp = emission.issue
        day = stamp.astimezone(ZONE).date()
        actual = actuals.get(stamp)
        if day < SELECTION:
            continue
        if stamp < CUT:
            cohorts["selection"].append((day, actual if stamp in received and received[stamp] <= CUT else None, emission))
            continue
        item = day, actual, emission
        cohorts["reserve"].append(item)
        if threshold is not None and actual is not None and actual >= threshold:
            cohorts["pointes"].append(item)
        if day in ATYPICAL:
            cohorts["atypiques"].append(item)
        if outages and any(start <= stamp < stop for start, stop in LOSSES):
            cohorts["pertes"].append(item)
        if outages and any(stop <= stamp < stop + 48 * HOUR for _, stop in LOSSES):
            cohorts["reprise"].append(item)
        journal.write(json_line({**case, **report_line(emission), "cible_mwh": actual,
                                 "reception_simulee_utc": received.get(stamp)}))
    missing = Counter(day for day, y, _ in cohorts["reserve"] if y is None)
    cohorts["jours_incomplets"] = [row for row in cohorts["reserve"] if row[0] in missing]
    baseline, selection = select_reference(cohorts.pop("selection"))
    summary = {key: summarize(items) for key, items in cohorts.items()}
    reasons = rejections(summary, baseline, outages)
    for entry in summary.values():
        for field in ("scores", "sorties"):
            entry[field]["repli"] = entry[field].pop("robuste")
        entry["choix_du_repli"] = entry.pop("modes_robuste")
        for pair in entry["comparaisons_appariees"].values():
            pair["repli"] = pair.pop("robuste")
    times = [entry.elapsed_ns["repli"] for _, _, entry in cohorts["reserve"]]
    return {"reference": baseline, "selection": selection, "cohortes": summary, "refus": reasons,
            "seuil_pointe_mwh": threshold, "temps_repli_ns": {"p95": percentile(times, .95), "max": max(times)}}


def negative_check(rows):
    cutoff_day = date.fromisoformat(PLAN["coupure_temoins"])
    cutoff = next(origins(cutoff_day, END, ZONE))
    issues = tuple(t for t in origins(cutoff_day - timedelta(days=15), END, ZONE) if t <= cutoff)
    source = make_observations(rows, False, False)
    modified = [row if row.received <= cutoff else replace(row, value=row.value * 5 + 500) for row in source]
    truncated = [row for row in source if row.received <= cutoff]
    normal = [report_line(emission) for emission in walk(source, issues)]
    return {"emissions": len(issues), "mesures_changees": len(source) - len(truncated),
            "mutation": normal == [report_line(emission) for emission in walk(modified, issues)],
            "retrait": normal == [report_line(emission) for emission in walk(truncated, issues)]}


def campaign(directory, destination):
    hashes = read_manifest(directory / "source.sha256")
    all_series, audit = load_part(directory, PLAN["extraction"], hashes)
    destination.mkdir()
    journal = destination / "previsions.jsonl.gz"
    result = {"plan_sha256": digest(PLAN_FILE), "sources": hashes, "audit": audit, "scenarios": {},
              "temoins_negatifs": {name: negative_check(base) for name, base in all_series.items()}}
    with journal.open("wb") as raw, GzipFile(fileobj=raw, filename="", mode="wb", mtime=0) as compressed:
        with TextIOWrapper(compressed, encoding="utf-8", newline="\n") as writer:
            for scenario, (delayed, outages) in SCENARIOS.items():
                results = result["scenarios"][scenario] = {}
                for name, base in all_series.items():
                    result_case = results[name] = scores_by_case(base, delayed, outages, writer,
                                                                 {"serie": name, "scenario": scenario})
                    print(f"{scenario} {name} {','.join(result_case['refus']) or 'réussi'}", flush=True)
    result["journal_sha256"] = digest(journal)
    result["acceptation"] = (all(not row["refus"] for data in result["scenarios"].values() for row in data.values())
                             and all(check["mesures_changees"] and check["mutation"] and check["retrait"]
                                     for check in result["temoins_negatifs"].values()))
    (destination / "scores.json").write_text(json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
                                              encoding="utf-8")
    return 0 if result["acceptation"] else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    test = sub.add_parser("evaluate")
    test.add_argument("sources", type=Path)
    test.add_argument("sortie", type=Path)
    single = sub.add_parser("predict")
    single.add_argument("historique", type=Path)
    single.add_argument("--issue", required=True, type=datetime.fromisoformat)
    options = parser.parse_args()
    try:
        if options.action == "evaluate":
            return campaign(options.sources, options.sortie)
        issue = options.issue
        if issue.utcoffset() is None:
            raise ValueError("fuseau d'émission UTC requis")
        rows = list(history(options.historique, issue))
        start = min((row.start for row in rows), default=issue)
        hours = max(0, int((issue - start) // HOUR))
        for emission in walk(rows, (issue - lag * HOUR for lag in range(hours, -1, -1))):
            last = emission
        sys.stdout.write(json_line({**report_line(last), "fin_cible_utc": issue + HOUR}))
        return 0
    except (ValueError, KeyError, OSError) as exc:
        print(f"repli D03 : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
