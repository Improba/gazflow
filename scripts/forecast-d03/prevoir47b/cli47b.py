#!/usr/bin/env python3
"""Évaluer l’activation D03 sur retard de réception, avec audit du journal."""

import argparse
from dataclasses import replace
from datetime import date, datetime, timedelta
from gzip import GzipFile, open as gzip_open
from io import TextIOWrapper
import json
from pathlib import Path
import sys

from politique import HOUR, PLAN, PLAN_FILE, late, walk
from campaign import (PLAN as D03_PLAN, SCENARIOS, digest, json_line, origins,
                      percentile, rejections, select_reference, serial, summarize)
from cli47 import common_scores, load, restore
from model import Emission, Observation, REFERENCES, STALENESS, ZONE

START, END = map(date.fromisoformat, PLAN["reserve"])
WARMUP = date.fromisoformat(PLAN["amorce"])
SELECTION = date.fromisoformat(PLAN["selection_de_la_reference"])
CUT = next(origins(START, END, ZONE))
STOP = next(origins(END, END + timedelta(days=1), ZONE))
LOSSES = tuple(tuple(map(datetime.fromisoformat, dates)) for dates in PLAN["pertes_utc"])
ATYPICAL = set(map(date.fromisoformat, PLAN["jours_atypiques"]))
SHADOWS = ("repli42", "secours45", "secours46", "secours47")
METHODS = (*REFERENCES, *SHADOWS, "robuste")
GROUPS = ("reserve", "pointes", "atypiques", "pertes", "hors_pertes", "perte_12h", "perte_72h",
          "reprise", "retard", "activation")
RECALAGE = "recalage_24h"


def observations(base, deferred, outages):
    return [Observation(stamp, row_end + timedelta(days=1) if deferred else stamp + 2 * HOUR, value)
            for stamp, row_end, value in base if stamp < STOP
            and (not outages or not any(start <= stamp < end for start, end in LOSSES))]


def scenario_cadence(deferred):
    return PLAN["cadences_reception_heures"]["differee" if deferred else "horaire"]


def report_line(row):
    emission, receipt, delayed = row
    output = serial(emission)
    output["secours47b"] = output.pop("robuste")
    return {**output, "reception_utile_utc": receipt, "retard_detecte": delayed}


def witnesses(rows, cadence):
    day = date.fromisoformat(PLAN["coupure_temoins"])
    cutoff = next(origins(day, END, ZONE))
    schedule = tuple(t for t in origins(day - timedelta(days=PLAN["duree_temoins_jours"]), END, ZONE) if t <= cutoff)
    visible = [row for row in rows if row.received <= cutoff]
    modified = [row if row.received <= cutoff else replace(row, value=row.value * 5 + 500) for row in rows]
    original = [report_line(row) for row in walk(rows, schedule, cadence)]
    return {"emissions": len(original), "mesures_changees": len(rows) - len(visible),
            "activations": sum(row["secours47b"] != row["secours46"] for row in original),
            "mutation": original == [report_line(row) for row in walk(modified, schedule, cadence)],
            "retrait": original == [report_line(row) for row in walk(visible, schedule, cadence)]}


def cohorts(data, threshold, outages):
    groups = {key: [] for key in GROUPS}
    for day, y, emission, delayed in data:
        row = day, y, emission
        stamp = emission.issue
        point = emission.predictions["robuste"].point
        groups["reserve"].append(row)
        if delayed:
            groups["retard"].append(row)
        if point is not None and point.source == RECALAGE:
            groups["activation"].append(row)
        if y is not None and threshold is not None and y >= threshold:
            groups["pointes"].append(row)
        if day in ATYPICAL:
            groups["atypiques"].append(row)
        losses = [(start, stop) for start, stop in LOSSES if outages and start <= stamp < stop]
        if losses:
            start, stop = losses[0]
            groups["pertes"].append(row)
            groups[f"perte_{(stop - start) // HOUR}h"].append(row)
        else:
            groups["hors_pertes"].append(row)
        if outages and any(stop <= stamp < stop + 48 * HOUR for _, stop in LOSSES):
            groups["reprise"].append(row)
    return groups


def score(data, rows, outages):
    receipts = {row.start: row.received for row in rows}
    threshold = percentile([row.value for row in rows if row.received <= CUT
                            and row.start.astimezone(ZONE).year == PLAN["annee_du_seuil_de_pointe"]],
                           D03_PLAN["pointe_centile"])
    selection, reserve = [], []
    for day, y, emission, delayed in data:
        if emission.issue < CUT:
            visible = emission.issue in receipts and receipts[emission.issue] <= CUT
            selection.append((day, y if visible else None, emission))
        else:
            reserve.append((day, y, emission, delayed))
    reference, reference_selection = select_reference(selection)
    groups = cohorts(reserve, threshold, outages)
    models = {}
    for method in (*SHADOWS, "robuste"):
        summaries = {key: summarize([(day, actual, replace(emission, predictions={**emission.predictions,
                        "robuste": emission.predictions[method]})) for day, actual, emission in items])
                     for key, items in groups.items()}
        models[method] = {"refus": rejections(summaries, reference, outages), "cohortes": summaries}
    intersections = {"secours": (*SHADOWS, "robuste"),
                     **{method: (method, "robuste") for method in (*SHADOWS, *REFERENCES)}}
    return {"reference": reference, "selection": reference_selection, "seuil_pointe_mwh": threshold,
            "modeles": models,
            "intersections": {key: {support: common_scores(items, methods)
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
            for scenario, (deferred, outages) in SCENARIOS.items():
                results = result["scenarios"][scenario] = {}
                controls = result["temoins_negatifs"][scenario] = {}
                for name, base in sources.items():
                    arrivals = observations(base, deferred, outages)
                    actuals = {stamp: value for stamp, _, value in base}
                    received = {row.start: row.received for row in arrivals}
                    data = []
                    cadence = scenario_cadence(deferred)
                    for item in walk(arrivals, origins(WARMUP, END, ZONE), cadence):
                        emission, _, delayed = item
                        stamp = emission.issue
                        day = stamp.astimezone(ZONE).date()
                        if day >= SELECTION:
                            data.append((day, actuals.get(stamp), emission, delayed))
                            writer.write(json_line({"serie": name, "scenario": scenario, **report_line(item),
                                                    "cible_mwh": actuals.get(stamp),
                                                    "reception_simulee_utc": received.get(stamp)}))
                    case = results[name] = score(data, arrivals, outages)
                    controls[name] = witnesses(arrivals, cadence)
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
    activations = 0
    with gzip_open(journal, "rt", encoding="utf-8") as reader:
        for scenario, (deferred, outages) in SCENARIOS.items():
            cadence = scenario_cadence(deferred)
            for name, base in sources.items():
                arrivals = observations(base, deferred, outages)
                received = {row.start: row.received for row in arrivals}
                actuals = {stamp: value for stamp, _, value in base}
                remaining = iter(sorted(arrivals, key=lambda row: row.received))
                waiting = next(remaining, None)
                latest = None
                receipts, data = set(), []
                for stamp in stamps:
                    row = json.loads(reader.readline())
                    checked += 1
                    target_receipt = received.get(stamp)
                    if (row["emission_utc"] != stamp.isoformat() or row["serie"] != name
                            or row["scenario"] != scenario or row["cible_mwh"] != actuals.get(stamp)
                            or row["reception_simulee_utc"] != (target_receipt.isoformat() if target_receipt else None)):
                        raise ValueError(f"cible, réception ou émission incohérente : {scenario} {name} {stamp}")
                    while waiting is not None and waiting.received <= stamp:
                        receipts.add(waiting.received.isoformat())
                        if latest is None or waiting.start > latest.start:
                            latest = waiting
                        waiting = next(remaining, None)
                    latest_start = latest.start if latest else None
                    latest_receipt = latest.received if latest else None
                    delayed = late(stamp, latest_receipt, cadence)
                    if (row["derniere_mesure_utc"] != (latest_start.isoformat() if latest_start else None)
                            or row["reception_utile_utc"] != (latest_receipt.isoformat() if latest_receipt else None)
                            or row["retard_detecte"] != delayed):
                        raise ValueError(f"fraîcheur ou retard incohérent : {scenario} {name} {stamp}")
                    predicted = {key: restore(row["secours47b" if key == "robuste" else key], receipts) for key in METHODS}
                    if predicted["robuste"] != predicted["secours47" if delayed else "secours46"]:
                        raise ValueError(f"politique de secours incohérente : {scenario} {name} {stamp}")
                    point = predicted["robuste"].point
                    if (point is None) != (latest is None or stamp - latest.start > STALENESS):
                        raise ValueError(f"abstention incohérente : {scenario} {name} {stamp}")
                    activations += point is not None and point.source == RECALAGE
                    data.append((stamp.astimezone(ZONE).date(), row["cible_mwh"],
                                 Emission(stamp, latest_start, predicted, {}, 0), delayed))
                if score(data, arrivals, outages) != saved["scenarios"][scenario][name]:
                    raise ValueError(f"scores reconstruits divergents : {scenario} {name}")
        if reader.readline():
            raise ValueError("émissions inattendues en fin de journal")
    return {"emissions_verifiees": checked, "recalages_verifies": activations,
            "journal_sha256": saved["journal_sha256"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("evaluate", "audit"))
    parser.add_argument("historique", type=Path)
    parser.add_argument("reserve", type=Path)
    parser.add_argument("sortie", type=Path)
    args = parser.parse_args()
    try:
        if args.action == "evaluate":
            return evaluate(args.historique, args.reserve, args.sortie)
        print(json.dumps(audit(args.historique, args.reserve, args.sortie), ensure_ascii=False))
        return 0
    except (ValueError, KeyError, OSError) as exc:
        print(f"secours D03 : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
