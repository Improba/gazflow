#!/usr/bin/env python3
"""Prévision expérimentale D03 et rejeu indépendant ODRÉ de janvier-février 2022."""

import argparse
from collections import Counter
from dataclasses import replace
from datetime import date, datetime, timedelta
from gzip import GzipFile, open as gzip_open
from io import TextIOWrapper
import json
from math import isclose
from pathlib import Path
import sys

from secours import HOUR, REFERENCES, ZONE, walk
from campaign import (PLAN as D03_PLAN, SCENARIOS, digest, json_line, load_part, origins,
                      percentile, rejections, select_reference, serial, summarize)
from cli import history
from model import Observation

HERE = Path(__file__).resolve().parent
PLAN_FILE = HERE / "plan.json"
PLAN = json.loads(PLAN_FILE.read_text(encoding="utf-8"))
START, END = map(date.fromisoformat, PLAN["reserve"])
WARMUP = date.fromisoformat(PLAN["amorce"])
SELECTION = date.fromisoformat(PLAN["selection_de_la_reference"])
CUT = next(origins(START, END, ZONE))
LOSSES = tuple(tuple(map(datetime.fromisoformat, dates)) for dates in PLAN["pertes_utc"])
ATYPICAL = set(map(date.fromisoformat, PLAN["jours_atypiques"]))


def observations(base, delayed, outages):
    return [Observation(stamp, (row_end + timedelta(days=1) if delayed else stamp + 2 * HOUR), value)
            for stamp, row_end, value in base
            if not outages or not in_loss(stamp)]


def in_loss(stamp):
    return any(start <= stamp < end for start, end in LOSSES)


def report_line(emission):
    output = serial(emission)
    output["secours"] = output.pop("robuste")
    return output


def negative_check(rows, delayed, outages):
    cutoff_day = date.fromisoformat(PLAN["coupure_temoins"])
    cutoff = next(origins(cutoff_day, END, ZONE))
    schedule = tuple(t for t in origins(cutoff_day - timedelta(days=31), END, ZONE) if t <= cutoff)
    rows = observations(rows, delayed, outages)
    modified = [row if row.received <= cutoff else replace(row, value=row.value * 5 + 500) for row in rows]
    removed = [row for row in rows if row.received <= cutoff]
    original = [report_line(emission) for emission in walk(rows, schedule)]
    return {"emissions": len(schedule), "mesures_changees": len(rows) - len(removed),
            "mutation": original == [report_line(emission) for emission in walk(modified, schedule)],
            "retrait": original == [report_line(emission) for emission in walk(removed, schedule)]}


def case_summary(base, delayed, outages, writer, case):
    rows = observations(base, delayed, outages)
    actuals = {stamp: value for stamp, _, value in base}
    received = {row.start: row.received for row in rows}
    threshold = percentile([row.value for row in rows if row.received <= CUT
                            and row.start.astimezone(ZONE).year == PLAN["annee_du_seuil_de_pointe"]],
                           D03_PLAN["pointe_centile"])
    cohorts = {key: [] for key in ("selection", "reserve", "pointes", "atypiques", "pertes", "reprise", "jours_incomplets")}
    for emission in walk(rows, origins(WARMUP, END, ZONE)):
        stamp = emission.issue
        day = stamp.astimezone(ZONE).date()
        if day < SELECTION:
            continue
        actual = actuals.get(stamp)
        if stamp < CUT:
            visible = stamp in received and received[stamp] <= CUT
            cohorts["selection"].append((day, actual if visible else None, emission))
            continue
        item = day, actual, emission
        cohorts["reserve"].append(item)
        if threshold is not None and actual is not None and actual >= threshold:
            cohorts["pointes"].append(item)
        if day in ATYPICAL:
            cohorts["atypiques"].append(item)
        if outages and in_loss(stamp):
            cohorts["pertes"].append(item)
        if outages and any(stop <= stamp < stop + 48 * HOUR for _, stop in LOSSES):
            cohorts["reprise"].append(item)
        writer.write(json_line({**case, **report_line(emission), "cible_mwh": actual,
                                "reception_simulee_utc": received.get(stamp)}))
    missing_days = Counter(day for day, y, _ in cohorts["reserve"] if y is None)
    cohorts["jours_incomplets"] = [row for row in cohorts["reserve"] if row[0] in missing_days]
    selected, selection = select_reference(cohorts.pop("selection"))
    summary = {key: summarize(items) for key, items in cohorts.items()}
    old = {key: summarize([(day, actual, replace(emission, predictions={**emission.predictions,
                              "robuste": emission.predictions["repli42"]}))
                           for day, actual, emission in items]) for key, items in cohorts.items()}
    timings = {kind: [row.elapsed_ns[kind] for _, _, row in cohorts["reserve"]]
               for kind in ("secours", "references", "repli42")}
    timings["ingestion_commune"] = [row.ingestion_ns for _, _, row in cohorts["reserve"]]
    return {"reference": selected, "selection": selection, "cohortes": summary, "cohortes_repli42": old,
            "seuil_pointe_mwh": threshold, "refus": rejections(summary, selected, outages),
            "refus_repli42": rejections(old, selected, outages),
            "temps_ns": {kind: {"p95": percentile(samples, .95), "max": max(samples)}
                         for kind, samples in timings.items()}}


def evaluate(sources, output):
    hashes = PLAN["sources_sha256"]
    all_series, source_audit = load_part(sources, PLAN["extraction"], hashes)
    output.mkdir()
    journal = output / "previsions.jsonl.gz"
    result = {"plan_sha256": digest(PLAN_FILE), "sources": hashes, "audit": source_audit,
              "scenarios": {}, "temoins_negatifs": {}}
    with journal.open("wb") as raw, GzipFile(fileobj=raw, filename="", mode="wb", mtime=0) as compressed:
        with TextIOWrapper(compressed, encoding="utf-8", newline="\n") as writer:
            for scenario, (delayed, outages) in SCENARIOS.items():
                results = result["scenarios"][scenario] = {}
                witnesses = result["temoins_negatifs"][scenario] = {}
                for name, base in all_series.items():
                    witnesses[name] = negative_check(base, delayed, outages)
                    results[name] = case_summary(base, delayed, outages, writer, {"serie": name, "scenario": scenario})
                    print(f"{scenario} {name} {','.join(results[name]['refus']) or 'réussi'}", flush=True)
    result["journal_sha256"] = digest(journal)
    result["acceptation"] = (all(not row["refus"] for data in result["scenarios"].values() for row in data.values())
                             and all(check["mesures_changees"] and check["mutation"] and check["retrait"]
                                     for checks in result["temoins_negatifs"].values() for check in checks.values()))
    (output / "scores.json").write_text(json.dumps(result, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
                                         encoding="utf-8")
    return 0 if result["acceptation"] else 1


def audit(sources, output):
    """Recalculer les effectifs et les erreurs appariées à partir du journal."""
    result = json.loads((output / "scores.json").read_text(encoding="utf-8"))
    journal = output / "previsions.jsonl.gz"
    if digest(journal) != result["journal_sha256"] or digest(PLAN_FILE) != result["plan_sha256"]:
        raise ValueError("empreinte du rejeu incohérente")
    all_series, _ = load_part(sources, PLAN["extraction"], PLAN["sources_sha256"])
    stamps = tuple(origins(START, END, ZONE))
    count = 0
    checked_pairs = 0
    with gzip_open(journal, "rt", encoding="utf-8") as reader:
        for scenario, (delayed, outages) in SCENARIOS.items():
            for name, base in all_series.items():
                report = result["scenarios"][scenario][name]
                actuals = {stamp: value for stamp, _, value in base}
                arrivals = sorted(((row_end + timedelta(days=1) if delayed else stamp + 2 * HOUR, stamp)
                                  for stamp, row_end, _ in base if not outages or not in_loss(stamp)))
                delivery = {stamp: receipt for receipt, stamp in arrivals}
                previous = iter(arrivals)
                next_row = next(previous, None)
                latest = None
                receipts = set()
                entries = []
                for stamp in stamps:
                    line = reader.readline()
                    if not line:
                        raise ValueError("journal tronqué")
                    row = json.loads(line)
                    count += 1
                    if (row["emission_utc"] != stamp.isoformat() or row["serie"] != name or row["scenario"] != scenario
                            or row["cible_mwh"] != actuals.get(stamp)):
                        raise ValueError(f"cible ou émission incohérente : {scenario} {name} {stamp}")
                    receipt = delivery.get(stamp)
                    if row["reception_simulee_utc"] != (receipt.isoformat() if receipt else None):
                        raise ValueError(f"réception simulée incohérente : {scenario} {name} {stamp}")
                    while next_row is not None and next_row[0] <= stamp:
                        received, observed = next_row
                        receipts.add(received.isoformat())
                        latest = observed if latest is None else max(latest, observed)
                        next_row = next(previous, None)
                    if row["derniere_mesure_utc"] != (latest.isoformat() if latest else None):
                        raise ValueError(f"mesure récente incohérente : {scenario} {name} {stamp}")
                    for method in (*REFERENCES, "secours", "repli42"):
                        forecast = row[method]
                        if any(forecast[field] is not None and forecast[field] not in receipts for field in
                               ("reception_max_utc", "reception_calage_utc")):
                            raise ValueError(f"réception invisible : {scenario} {name} {stamp} {method}")
                        if forecast["basse_mwh"] is not None and not (
                                0 <= forecast["basse_mwh"] <= forecast["mwh"] <= forecast["haute_mwh"]):
                            raise ValueError(f"intervalle incohérent : {scenario} {name} {stamp} {method}")
                    stale = latest is None or stamp - latest > timedelta(days=7)
                    if stale != (row["secours"]["mwh"] is None):
                        raise ValueError(f"abstention incohérente : {scenario} {name} {stamp}")
                    entries.append((stamp, row))
                threshold = report["seuil_pointe_mwh"]
                strata = {
                    "reserve": entries,
                    "pertes": [(stamp, row) for stamp, row in entries if outages and in_loss(stamp)],
                    "reprise": [(stamp, row) for stamp, row in entries if outages and
                                any(stop <= stamp < stop + 48 * HOUR for _, stop in LOSSES)],
                    "pointes": [(stamp, row) for stamp, row in entries if threshold is not None and
                                row["cible_mwh"] is not None and row["cible_mwh"] >= threshold],
                    "atypiques": [(stamp, row) for stamp, row in entries if stamp.astimezone(ZONE).date() in ATYPICAL],
                }
                for stratum, selected in strata.items():
                    cases = [row for _, row in selected if row["cible_mwh"] is not None]
                    for candidate, key in (("secours", "cohortes"), ("repli42", "cohortes_repli42")):
                        stats = report[key][stratum]
                        if stats["cibles"] != len(cases) or stats["emissions"] != len(selected):
                            raise ValueError(f"effectifs incohérents : {scenario} {name} {stratum}")
                        intervals = [(row["cible_mwh"], row[candidate]["basse_mwh"], row[candidate]["haute_mwh"])
                                     for row in cases if row[candidate]["basse_mwh"] is not None]
                        coverage = sum(low <= y <= high for y, low, high in intervals) / len(intervals) if intervals else None
                        if (stats["scores"]["robuste"]["intervalle_n"] != len(intervals)
                                or stats["scores"]["robuste"]["couverture"] != coverage):
                            raise ValueError(f"couverture incohérente : {scenario} {name} {stratum} {candidate}")
                        for ref in REFERENCES:
                            paired = [row for row in cases if row[ref]["mwh"] is not None and row[candidate]["mwh"] is not None]
                            published = stats["comparaisons_appariees"][ref]
                            if published["n"] != len(paired):
                                raise ValueError(f"paires incohérentes : {scenario} {name} {stratum} {ref}")
                            for method, field in ((ref, "reference"), (candidate, "robuste")):
                                errors = [abs(row[method]["mwh"] - row["cible_mwh"]) for row in paired]
                                saved = published[field]["mae"]
                                if ((errors and (saved is None or not isclose(saved, sum(errors) / len(errors), rel_tol=1e-12)))
                                        or (not errors and saved is not None)):
                                    raise ValueError(f"MAE incohérente : {scenario} {name} {stratum} {method}")
                            checked_pairs += len(paired)
        if reader.readline():
            raise ValueError("émissions inattendues en fin de journal")
    return {"emissions_verifiees": count, "paires_recalculees_avec_recouvrements": checked_pairs,
            "journal_sha256": result["journal_sha256"]}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    for action in ("evaluate", "audit"):
        command = commands.add_parser(action)
        command.add_argument("sources", type=Path)
        command.add_argument("sortie", type=Path)
    predict = commands.add_parser("predict", help="émettre avec le modèle expérimental")
    predict.add_argument("historique", type=Path)
    predict.add_argument("--issue", required=True, type=datetime.fromisoformat)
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
        for last in walk(rows, (issue - lag * HOUR for lag in range(hours, -1, -1))):
            pass
        sys.stdout.write(json_line({**report_line(last), "fin_cible_utc": issue + HOUR}))
        return 0
    except (ValueError, KeyError, OSError) as exc:
        print(f"secours D03 : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
