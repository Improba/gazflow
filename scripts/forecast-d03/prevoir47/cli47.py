#!/usr/bin/env python3
"""Émettre et auditer le recalage D03 sur une réserve chronologique ODRÉ."""

import argparse
from dataclasses import replace
from datetime import date, datetime, timedelta
from gzip import GzipFile, open as gzip_open
from io import TextIOWrapper
import json
from pathlib import Path
import sys

from recalage import CONFIG, HOUR, PLAN, PLAN_FILE, STALENESS, ZONE, walk
from campaign import (PLAN as D03_PLAN, SCENARIOS, digest, json_line, load_part, origins,
                      percentile, rejections, select_reference, serial, summarize)
from cli import history
from cli46 import cadence, common_scores, restore
from model import Emission, Observation, REFERENCES

START, END = map(date.fromisoformat, PLAN["reserve"])
WARMUP = date.fromisoformat(PLAN["amorce"])
SELECTION = date.fromisoformat(PLAN["selection_de_la_reference"])
CUT = next(origins(START, END, ZONE))
LOSSES = tuple(tuple(map(datetime.fromisoformat, dates)) for dates in PLAN["pertes_utc"])
ATYPICAL = set(map(date.fromisoformat, PLAN["jours_atypiques"]))
SHADOWS = ("repli42", "secours45", "secours46")
METHODS = (*REFERENCES, *SHADOWS, "robuste")
RECALAGE = "recalage_24h"


def load(historical, recent):
    extractions = PLAN["extractions"]
    sources = {}
    audit = {}
    for folder, spec in zip((historical, recent), extractions, strict=True):
        panel, checked = load_part(folder, spec["periode"], spec["sources_sha256"])
        audit[spec["periode"][0]] = checked
        for name, rows in panel.items():
            sources.setdefault(name, []).extend(rows)
    for name, rows in sources.items():
        if any(before[0] >= after[0] for before, after in zip(rows, rows[1:])):
            raise ValueError(f"grille de mesures non monotone : {name}")
    return sources, audit


def observations(base, delayed, outages):
    return [Observation(stamp, row_end + timedelta(days=1) if delayed else stamp + 2 * HOUR, value)
            for stamp, row_end, value in base
            if stamp < END_UTC and (not outages or not any(start <= stamp < end for start, end in LOSSES))]


END_UTC = next(origins(END, END + timedelta(days=1), ZONE))


def report_line(emission):
    output = serial(emission)
    output["secours47"] = output.pop("robuste")
    return output


def negative_check(rows, delayed):
    day = date.fromisoformat(PLAN["coupure_temoins"])
    cutoff = next(origins(day, END, ZONE))
    schedule = tuple(t for t in origins(day - timedelta(days=45), END, ZONE) if t <= cutoff)
    removed = [row for row in rows if row.received <= cutoff]
    modified = [row if row.received <= cutoff else replace(row, value=row.value * 5 + 500) for row in rows]
    original = [report_line(emission) for emission in walk(rows, schedule, cadence(delayed))]
    return {"emissions": len(schedule), "mesures_changees": len(rows) - len(removed),
            "activations": sum(row["secours47"]["mode"] == RECALAGE for row in original),
            "mutation": original == [report_line(emission) for emission in walk(modified, schedule, cadence(delayed))],
            "retrait": original == [report_line(emission) for emission in walk(removed, schedule, cadence(delayed))]}


def build_cohorts(rows, threshold, outages):
    groups = {key: [] for key in ("reserve", "pointes", "atypiques", "pertes", "perte_12h", "perte_72h",
                                 "reprise", "degrade", "activation", "jours_incomplets")}
    incomplete = {day for day, y, _ in rows if y is None}
    for item in rows:
        day, actual, emission = item
        stamp = emission.issue
        point = emission.predictions["robuste"].point
        groups["reserve"].append(item)
        if day in incomplete:
            groups["jours_incomplets"].append(item)
        if emission.latest_observed is not None and stamp - emission.latest_observed > CONFIG["age_activation_strict_heures"] * HOUR:
            groups["degrade"].append(item)
        if point is not None and point.source == RECALAGE:
            groups["activation"].append(item)
        if actual is not None and threshold is not None and actual >= threshold:
            groups["pointes"].append(item)
        if day in ATYPICAL:
            groups["atypiques"].append(item)
        if outages:
            for start, stop in LOSSES:
                if start <= stamp < stop:
                    groups["pertes"].append(item)
                    groups[f"perte_{(stop - start) // HOUR}h"].append(item)
                if stop <= stamp < stop + 48 * HOUR:
                    groups["reprise"].append(item)
    return groups


def score(rows, arrivals, outages):
    receipts = {row.start: row.received for row in arrivals}
    threshold = percentile([row.value for row in arrivals if row.received <= CUT
                            and row.start.astimezone(ZONE).year == PLAN["annee_du_seuil_de_pointe"]],
                           D03_PLAN["pointe_centile"])
    selection, reserve = [], []
    for day, actual, emission in rows:
        if emission.issue < CUT:
            visible = emission.issue in receipts and receipts[emission.issue] <= CUT
            selection.append((day, actual if visible else None, emission))
        else:
            reserve.append((day, actual, emission))
    groups = build_cohorts(reserve, threshold, outages)
    reference, reference_selection = select_reference(selection)
    models = {}
    for method in (*SHADOWS, "robuste"):
        summaries = {key: summarize([(day, actual, replace(emission, predictions={**emission.predictions,
                        "robuste": emission.predictions[method]})) for day, actual, emission in items])
                     for key, items in groups.items()}
        models[method] = {"refus": rejections(summaries, reference, outages), "cohortes": summaries}
    intersections = {"secours": (*SHADOWS, "robuste"), "toutes_references": METHODS,
                     **{ref: (*SHADOWS, "robuste", ref) for ref in REFERENCES},
                     **{f"paire_{ref}": (ref, "robuste") for ref in (*SHADOWS, *REFERENCES)}}
    return {"reference": reference, "selection": reference_selection, "seuil_pointe_mwh": threshold,
            "modeles": models, "intersections": {key: {support: common_scores(items, methods)
                                                       for support, methods in intersections.items()}
                                                  for key, items in groups.items()}}


def evaluate(historical, recent, output):
    sources, source_audit = load(historical, recent)
    output.mkdir()
    journal = output / "previsions.jsonl.gz"
    result = {"plan_sha256": digest(PLAN_FILE), "audit_sources": source_audit,
              "scenarios": {}, "temoins_negatifs": {}}
    with journal.open("wb") as raw, GzipFile(fileobj=raw, filename="", mode="wb", mtime=0) as compressed:
        with TextIOWrapper(compressed, encoding="utf-8", newline="\n") as writer:
            for scenario, (delayed, outages) in SCENARIOS.items():
                results = result["scenarios"][scenario] = {}
                witnesses = result["temoins_negatifs"][scenario] = {}
                for name, base in sources.items():
                    arrivals = observations(base, delayed, outages)
                    received = {row.start: row.received for row in arrivals}
                    actuals = {stamp: value for stamp, _, value in base}
                    data = []
                    for row in walk(arrivals, origins(WARMUP, END, ZONE), cadence(delayed)):
                        stamp = row.issue
                        day = stamp.astimezone(ZONE).date()
                        if day >= SELECTION:
                            data.append((day, actuals.get(stamp), row))
                            writer.write(json_line({"serie": name, "scenario": scenario, **report_line(row),
                                                    "cible_mwh": actuals.get(stamp),
                                                    "reception_simulee_utc": received.get(stamp)}))
                    case = results[name] = score(data, arrivals, outages)
                    timings = [row.elapsed_ns["secours47_increment"] for _, _, row in data if row.issue >= CUT]
                    case["increment_ns"] = {"p95": percentile(timings, .95), "max": max(timings)}
                    witnesses[name] = negative_check(arrivals, delayed)
                    print(f"{scenario} {name} {','.join(case['modeles']['robuste']['refus']) or 'réussi'}", flush=True)
    result["journal_sha256"] = digest(journal)
    result["acceptation"] = (all(not row["modeles"]["robuste"]["refus"] for data in result["scenarios"].values()
                                  for row in data.values()) and all(check["mesures_changees"] and check["mutation"]
                                  and check["retrait"] for checks in result["temoins_negatifs"].values()
                                  for check in checks.values()))
    (output / "scores.json").write_text(json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
                                         encoding="utf-8")
    return 0 if result["acceptation"] else 1


def audit(historical, recent, output):
    saved = json.loads((output / "scores.json").read_text(encoding="utf-8"))
    journal = output / "previsions.jsonl.gz"
    if digest(journal) != saved["journal_sha256"] or digest(PLAN_FILE) != saved["plan_sha256"]:
        raise ValueError("empreinte de rejeu incohérente")
    sources, source_audit = load(historical, recent)
    if source_audit != saved["audit_sources"]:
        raise ValueError("relevé du lecteur incohérent")
    stamps = tuple(origins(SELECTION, END, ZONE))
    checked = 0
    intersections = 0
    with gzip_open(journal, "rt", encoding="utf-8") as reader:
        for scenario, (delayed, outages) in SCENARIOS.items():
            for name, base in sources.items():
                arrivals = observations(base, delayed, outages)
                received = {row.start: row.received for row in arrivals}
                actuals = {stamp: value for stamp, _, value in base}
                remaining = iter(sorted(arrivals, key=lambda row: row.received))
                waiting = next(remaining, None)
                latest = None
                receipts, data = set(), []
                for stamp in stamps:
                    row = json.loads(reader.readline())
                    checked += 1
                    receipt = received.get(stamp)
                    if (row["emission_utc"] != stamp.isoformat() or row["serie"] != name
                            or row["scenario"] != scenario or row["cible_mwh"] != actuals.get(stamp)
                            or row["reception_simulee_utc"] != (receipt.isoformat() if receipt else None)):
                        raise ValueError(f"cible, réception ou émission incohérente : {scenario} {name} {stamp}")
                    while waiting is not None and waiting.received <= stamp:
                        receipts.add(waiting.received.isoformat())
                        if latest is None or waiting.start > latest:
                            latest = waiting.start
                        waiting = next(remaining, None)
                    if row["derniere_mesure_utc"] != (latest.isoformat() if latest else None):
                        raise ValueError(f"fraîcheur incohérente : {scenario} {name} {stamp}")
                    predicted = {key: restore(row["secours47" if key == "robuste" else key], receipts) for key in METHODS}
                    point = predicted["robuste"].point
                    if (point is None) != (latest is None or stamp - latest > STALENESS):
                        raise ValueError(f"abstention incohérente : {scenario} {name} {stamp}")
                    if point is not None and point.source == RECALAGE:
                        if stamp - latest <= CONFIG["age_activation_strict_heures"] * HOUR:
                            raise ValueError(f"recalage déclenché prématurément : {scenario} {name} {stamp}")
                    elif predicted["robuste"] != predicted["secours46"]:
                        raise ValueError(f"repli incohérent : {scenario} {name} {stamp}")
                    data.append((stamp.astimezone(ZONE).date(), row["cible_mwh"], Emission(stamp, latest, predicted, {}, 0)))
                evaluated = score(data, arrivals, outages)
                published = {key: value for key, value in saved["scenarios"][scenario][name].items() if key != "increment_ns"}
                if evaluated != published:
                    raise ValueError(f"scores reconstruits divergents : {scenario} {name}")
                intersections += sum(entry["n"] for sets in evaluated["intersections"].values() for entry in sets.values())
        if reader.readline():
            raise ValueError("émissions inattendues en fin de journal")
    return {"emissions_verifiees": checked, "cibles_dans_les_intersections_avec_recouvrements": intersections,
            "journal_sha256": saved["journal_sha256"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    for action in ("evaluate", "audit"):
        command = commands.add_parser(action)
        command.add_argument("historique", type=Path)
        command.add_argument("reserve", type=Path)
        command.add_argument("sortie", type=Path)
    predict = commands.add_parser("predict", help="émettre avec le secours expérimental")
    predict.add_argument("historique", type=Path)
    predict.add_argument("--issue", required=True, type=datetime.fromisoformat)
    predict.add_argument("--reception", choices=("horaire", "differee"), default="horaire")
    options = parser.parse_args()
    try:
        if options.action == "evaluate":
            return evaluate(options.historique, options.reserve, options.sortie)
        if options.action == "audit":
            print(json.dumps(audit(options.historique, options.reserve, options.sortie), ensure_ascii=False))
            return 0
        issue = options.issue
        if issue.utcoffset() != timedelta(0) or issue.minute or issue.second or issue.microsecond:
            raise ValueError("émission à une heure entière UTC requise")
        rows = list(history(options.historique, issue))
        start = min((row.start for row in rows), default=issue)
        hours = max(0, int((issue - start) // HOUR))
        for last in walk(rows, (issue - lag * HOUR for lag in range(hours, -1, -1)),
                         cadence(options.reception == "differee")):
            pass
        sys.stdout.write(json_line({**report_line(last), "fin_cible_utc": issue + HOUR}))
        return 0
    except (ValueError, KeyError, OSError) as exc:
        print(f"secours D03 : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
