#!/usr/bin/env python3
"""Prévision D03 et campagne scellée ODRÉ de mars et avril 2022."""

import argparse
from dataclasses import replace
from datetime import date, datetime, timedelta
from gzip import GzipFile, open as gzip_open
from io import TextIOWrapper
import json
from math import isfinite
from pathlib import Path
import sys

from interruption import HOUR, PLAN, PLAN_FILE, REFERENCES, STALENESS, ZONE, walk
from campaign import (PLAN as D03_PLAN, SCENARIOS, digest, json_line, load_part, origins,
                      own_scores, percentile, rejections, select_reference, serial, summarize)
from cli import history
from model import Emission, Forecast, Observation, Point

START, END = map(date.fromisoformat, PLAN["reserve"])
WARMUP = date.fromisoformat(PLAN["amorce"])
SELECTION = date.fromisoformat(PLAN["selection_de_la_reference"])
CUT = next(origins(START, END, ZONE))
LOSSES = tuple(tuple(map(datetime.fromisoformat, dates)) for dates in PLAN["pertes_utc"])
ATYPICAL = set(map(date.fromisoformat, PLAN["jours_atypiques"]))
MODELS = ("repli42", "secours45", "robuste")
METHODS = (*REFERENCES, *MODELS)


def observations(base, delayed, outages):
    return [Observation(stamp, row_end + timedelta(days=1) if delayed else stamp + 2 * HOUR, value)
            for stamp, row_end, value in base
            if not outages or not any(start <= stamp < end for start, end in LOSSES)]


def cadence(delayed):
    return PLAN["cadences_reception_heures"]["differee" if delayed else "horaire"]


def report_line(emission):
    output = serial(emission)
    output["secours46"] = output.pop("robuste")
    return output


def negative_check(rows, delayed):
    cutoff_day = date.fromisoformat(PLAN["coupure_temoins"])
    cutoff = next(origins(cutoff_day, END, ZONE))
    schedule = tuple(t for t in origins(cutoff_day - timedelta(days=45), END, ZONE) if t <= cutoff)
    removed = [row for row in rows if row.received <= cutoff]
    modified = [row if row.received <= cutoff else replace(row, value=row.value * 5 + 500) for row in rows]
    original = [report_line(emission) for emission in walk(rows, schedule, cadence(delayed))]
    return {"emissions": len(schedule), "mesures_changees": len(rows) - len(removed),
            "activations": sum(row["secours46"]["mode"].startswith("interruption_") for row in original),
            "mutation": original == [report_line(emission) for emission in walk(modified, schedule, cadence(delayed))],
            "retrait": original == [report_line(emission) for emission in walk(removed, schedule, cadence(delayed))]}


def cohorts_for(rows, threshold, outages):
    strata = {key: [] for key in ("reserve", "pointes", "atypiques", "pertes", "perte_12h", "perte_72h",
                                 "reprise", "activation", "jours_incomplets")}
    for item in rows:
        day, actual, emission = item
        stamp = emission.issue
        strata["reserve"].append(item)
        point = emission.predictions["robuste"].point
        if point is not None and point.source.startswith("interruption_"):
            strata["activation"].append(item)
        if actual is not None and threshold is not None and actual >= threshold:
            strata["pointes"].append(item)
        if day in ATYPICAL:
            strata["atypiques"].append(item)
        if outages:
            for start, stop in LOSSES:
                if start <= stamp < stop:
                    strata["pertes"].append(item)
                    strata[f"perte_{(stop - start) // HOUR}h"].append(item)
                if stop <= stamp < stop + 48 * HOUR:
                    strata["reprise"].append(item)
    incomplete = {day for day, y, _ in rows if y is None}
    strata["jours_incomplets"] = [row for row in rows if row[0] in incomplete]
    return strata


def common_scores(rows, methods):
    common = [row for row in rows if row[1] is not None and
              all(row[2].predictions[name].point is not None for name in methods)]
    return {"n": len(common), "scores": {name: own_scores(common, name) for name in methods}}


def score(rows, selection, threshold, outages):
    cohorts = cohorts_for(rows, threshold, outages)
    reference, reference_selection = select_reference(selection)
    by_model = {}
    for method in MODELS:
        summaries = {key: summarize([(day, actual, replace(emission, predictions={**emission.predictions,
                        "robuste": emission.predictions[method]})) for day, actual, emission in items])
                     for key, items in cohorts.items()}
        by_model[method] = {"refus": rejections(summaries, reference, outages), "cohortes": summaries}
    intersections = {"modeles": MODELS, "toutes_references": METHODS,
                     **{ref: (*MODELS, ref) for ref in REFERENCES}}
    return {"reference": reference, "selection": reference_selection, "seuil_pointe_mwh": threshold,
            "modeles": by_model, "intersections": {key: {support: common_scores(items, methods)
                                                          for support, methods in intersections.items()}
                                                  for key, items in cohorts.items()}}


def threshold_at_cut(rows):
    return percentile([row.value for row in rows if row.received <= CUT
                       and row.start.astimezone(ZONE).year == PLAN["annee_du_seuil_de_pointe"]],
                      D03_PLAN["pointe_centile"])


def split(rows, receipts):
    selection, reserve = [], []
    for day, actual, emission in rows:
        if emission.issue < CUT:
            visible = emission.issue in receipts and receipts[emission.issue] <= CUT
            selection.append((day, actual if visible else None, emission))
        else:
            reserve.append((day, actual, emission))
    return selection, reserve


def evaluate(sources, output):
    all_series, source_audit = load_part(sources, PLAN["extraction"], PLAN["sources_sha256"])
    output.mkdir()
    journal = output / "previsions.jsonl.gz"
    result = {"plan_sha256": digest(PLAN_FILE), "sources": PLAN["sources_sha256"], "audit_sources": source_audit,
              "scenarios": {}, "temoins_negatifs": {}}
    with journal.open("wb") as raw, GzipFile(fileobj=raw, filename="", mode="wb", mtime=0) as compressed:
        with TextIOWrapper(compressed, encoding="utf-8", newline="\n") as writer:
            for scenario, (delayed, outages) in SCENARIOS.items():
                results = result["scenarios"][scenario] = {}
                witnesses = result["temoins_negatifs"][scenario] = {}
                for name, base in all_series.items():
                    arrivals = observations(base, delayed, outages)
                    received = {row.start: row.received for row in arrivals}
                    actuals = {stamp: value for stamp, _, value in base}
                    data = []
                    for emission in walk(arrivals, origins(WARMUP, END, ZONE), cadence(delayed)):
                        stamp = emission.issue
                        day = stamp.astimezone(ZONE).date()
                        if day >= SELECTION:
                            data.append((day, actuals.get(stamp), emission))
                            writer.write(json_line({"serie": name, "scenario": scenario, **report_line(emission),
                                                    "cible_mwh": actuals.get(stamp),
                                                    "reception_simulee_utc": received.get(stamp)}))
                    selection, reserve = split(data, received)
                    case = results[name] = score(reserve, selection, threshold_at_cut(arrivals), outages)
                    timings = {kind: [row.elapsed_ns[kind] for _, _, row in reserve] for kind in reserve[0][2].elapsed_ns}
                    timings["ingestion_commune"] = [row.ingestion_ns for _, _, row in reserve]
                    timings["secours46_avec_45"] = [row.elapsed_ns["secours46_increment"] + row.elapsed_ns["secours45"]
                                                   for _, _, row in reserve]
                    case["temps_ns"] = {key: {"p95": percentile(samples, .95), "max": max(samples)}
                                        for key, samples in timings.items()}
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


def restore(record, receipts):
    value = record["mwh"]
    observed, calibration = (record[key] for key in ("reception_max_utc", "reception_calage_utc"))
    if any(stamp is not None and stamp not in receipts for stamp in (observed, calibration)):
        raise ValueError("réception invisible dans le journal")
    low, high = record["basse_mwh"], record["haute_mwh"]
    if value is None:
        if record["mode"] != "abstention" or any(x is not None for x in (observed, calibration, low, high)):
            raise ValueError("abstention incohérente")
        return Forecast(None)
    if observed is None or value < 0 or not isfinite(value):
        raise ValueError("prévision incohérente")
    if low is not None or high is not None or calibration is not None:
        if low is None or high is None or calibration is None or not isfinite(high) or not 0 <= low <= value <= high:
            raise ValueError("intervalle incohérent")
    return Forecast(Point(value, datetime.fromisoformat(observed), record["mode"]), low, high,
                    datetime.fromisoformat(calibration) if calibration is not None else None)


def audit(sources, output):
    """Reconstituer les émissions du journal et vérifier les scores et disponibilités."""
    saved = json.loads((output / "scores.json").read_text(encoding="utf-8"))
    journal = output / "previsions.jsonl.gz"
    if digest(journal) != saved["journal_sha256"] or digest(PLAN_FILE) != saved["plan_sha256"]:
        raise ValueError("empreinte de rejeu incohérente")
    all_series, _ = load_part(sources, PLAN["extraction"], PLAN["sources_sha256"])
    stamps = tuple(origins(SELECTION, END, ZONE))
    checked = 0
    intersections = 0
    with gzip_open(journal, "rt", encoding="utf-8") as reader:
        for scenario, (delayed, outages) in SCENARIOS.items():
            for name, base in all_series.items():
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
                        if latest is None or waiting.start > latest.start:
                            latest = waiting
                        waiting = next(remaining, None)
                    latest_stamp = latest.start if latest is not None else None
                    if row["derniere_mesure_utc"] != (latest_stamp.isoformat() if latest_stamp else None):
                        raise ValueError(f"fraîcheur incohérente : {scenario} {name} {stamp}")
                    predicted = {key: restore(row["secours46" if key == "robuste" else key], receipts) for key in METHODS}
                    point = predicted["robuste"].point
                    if (point is None) != (latest is None or stamp - latest.start > STALENESS):
                        raise ValueError(f"abstention incohérente : {scenario} {name} {stamp}")
                    if point is not None and point.source.startswith("interruption_"):
                        if stamp - latest.received < cadence(delayed) * HOUR:
                            raise ValueError(f"interruption déclenchée prématurément : {scenario} {name} {stamp}")
                    elif predicted["robuste"] != predicted["secours45"]:
                        raise ValueError(f"repli incohérent : {scenario} {name} {stamp}")
                    data.append((stamp.astimezone(ZONE).date(), row["cible_mwh"], Emission(stamp, latest_stamp, predicted, {}, 0)))
                selection, reserve = split(data, received)
                evaluated = score(reserve, selection, threshold_at_cut(arrivals), outages)
                published = {key: value for key, value in saved["scenarios"][scenario][name].items() if key != "temps_ns"}
                if evaluated != published:
                    raise ValueError(f"scores reconstruits divergents : {scenario} {name}")
                intersections += sum(entry["n"] for sets in evaluated["intersections"].values() for entry in sets.values())
        if reader.readline():
            raise ValueError("émissions inattendues en fin de journal")
    return {"emissions_verifiees": checked, "cibles_dans_les_intersections_avec_recouvrements": intersections,
            "journal_sha256": saved["journal_sha256"]}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    for action in ("evaluate", "audit"):
        command = commands.add_parser(action)
        command.add_argument("sources", type=Path)
        command.add_argument("sortie", type=Path)
    predict = commands.add_parser("predict", help="émettre avec le secours expérimental")
    predict.add_argument("historique", type=Path)
    predict.add_argument("--issue", required=True, type=datetime.fromisoformat)
    predict.add_argument("--reception", choices=PLAN["cadences_reception_heures"], default="horaire")
    options = parser.parse_args(argv)
    try:
        if options.action == "evaluate":
            return evaluate(options.sources, options.sortie)
        if options.action == "audit":
            print(json.dumps(audit(options.sources, options.sortie), ensure_ascii=False))
            return 0
        issue = options.issue
        if issue.utcoffset() != timedelta(0) or issue.minute or issue.second or issue.microsecond:
            raise ValueError("émission à une heure entière UTC requise")
        rows = list(history(options.historique, issue))
        start = min((row.start for row in rows), default=issue)
        hours = max(0, int((issue - start) // HOUR))
        for last in walk(rows, (issue - lag * HOUR for lag in range(hours, -1, -1)),
                         PLAN["cadences_reception_heures"][options.reception]):
            pass
        sys.stdout.write(json_line({**report_line(last), "fin_cible_utc": issue + HOUR}))
        return 0
    except (ValueError, KeyError, OSError) as exc:
        print(f"secours D03 : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
