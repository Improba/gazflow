"""Campagne ODRÉ de novembre 2026 et conservation des échecs."""

from collections import Counter
from datetime import date, datetime, timedelta
from gzip import GzipFile
from io import TextIOWrapper
import json
from math import ceil
from pathlib import Path
from statistics import mean
from urllib.parse import urlencode
from urllib.request import urlopen

from model import HOUR, METHODS, REFERENCES, ZONE, Observation, forecast
from evaluate import digest, load_source, origins

HERE = Path(__file__).resolve().parent
D03 = HERE.parents[2] / "docs/testing/forecast-d03"
PLAN_FILE = HERE / "plan.json"
PLAN = json.loads(PLAN_FILE.read_text(encoding="utf-8"))
SOURCES = D03 / "sources.json"
SPECS = json.loads(SOURCES.read_text(encoding="utf-8"))["files"]
SCENARIOS = {"horaire": (False, False), "differee": (True, False),
             "horaire_pertes": (False, True), "differee_pertes": (True, True)}
LOSSES = tuple(tuple(map(datetime.fromisoformat, dates)) for dates in PLAN["pertes_utc"])
TEST_START, TEST_STOP = map(date.fromisoformat, PLAN["reserve"])
SELECT_START = date.fromisoformat(PLAN["selection_de_la_reference"])
WARMUP = date.fromisoformat(PLAN["amorce"])
GATES = PLAN["criteres_par_serie_et_reception"]


def fetch(destination):
    destination.mkdir()
    field = "date"
    start, stop = PLAN["reserve"]
    query = urlencode({"where": f"{field} >= date'{start}' and {field} < date'{stop}'",
                       "order_by": "date,operateur", "use_labels": "false"})
    entries = []
    for spec in SPECS:
        url = ("https://odre.opendatasoft.com/api/explore/v2.1/catalog/datasets/"
               f"{spec['dataset']}/exports/csv?{query}")
        path = destination / spec["file"]
        with urlopen(url, timeout=45) as response:
            data = response.read(8 * 1024 * 1024 + 1)
        if len(data) > 8 * 1024 * 1024 or not data.splitlines() or b";" not in data.splitlines()[0]:
            raise ValueError(f"export CSV invalide : {path.name}")
        path.write_bytes(data)
        entries.append(f"{digest(path)}  {path.name}\n")
    (destination / "source.sha256").write_text("".join(entries), encoding="utf-8")


def load_part(directory, period, hashes):
    series = {}
    audit = {}
    for source in SPECS:
        filename = source["file"]
        path = directory / filename
        if digest(path) != hashes.get(filename):
            raise ValueError(f"empreinte non conforme : {path}")
        spec = dict(source)
        if filename == "regional.csv":
            spec["targets"] = {**source["targets"], **PLAN["trajectoires_regionales_additionnelles"]}
        panel, counts = load_source(path, spec, ZONE, {"data_start": period[0], "holdout": period})
        audit[filename] = {"source": counts, "series": {name: counts for name, (_, counts) in panel.items()}}
        for name, (base, _) in panel.items():
            series[name] = base
    return series, audit


def read_manifest(path):
    return {name: checksum for checksum, name in (line.split() for line in path.read_text().splitlines())}


def observations(base, delayed, outages):
    for stamp, row_end, value in base:
        if outages and any(start <= stamp < stop for start, stop in LOSSES):
            continue
        received = row_end + timedelta(days=1) if delayed else stamp + 2 * HOUR
        yield Observation(stamp, received, value)


def percentile(values, fraction):
    return sorted(values)[ceil(len(values) * fraction) - 1] if values else None


def own_scores(rows, method):
    errors = []
    intervals = []
    for _, actual, emission in rows:
        pred = emission.predictions[method]
        if actual is None or pred.point is None:
            continue
        errors.append(pred.point.value - actual)
        if pred.low is not None:
            intervals.append((actual, pred.low, pred.high))
    return {
        "n": len(errors), "mae": mean(map(abs, errors)) if errors else None,
        "biais": mean(errors) if errors else None, "intervalle_n": len(intervals),
        "couverture": mean(low <= y <= high for y, low, high in intervals) if intervals else None,
        "largeur": mean(high - low for _, low, high in intervals) if intervals else None,
        "winkler": mean(high - low + 20 * max(low - y, y - high, 0) for y, low, high in intervals)
        if intervals else None,
    }


def compare(rows, method):
    paired = [row for row in rows if row[1] is not None and all(
        row[2].predictions[name].point is not None for name in (method, "robuste"))]
    return {"n": len(paired), "reference": own_scores(paired, method), "robuste": own_scores(paired, "robuste")}


def summarize(rows):
    return {
        "emissions": len(rows), "cibles": sum(actual is not None for _, actual, _ in rows),
        "sorties": {name: sum(row[2].predictions[name].point is not None for row in rows) for name in METHODS},
        "scores": {name: own_scores(rows, name) for name in METHODS},
        "comparaisons_appariees": {name: compare(rows, name) for name in REFERENCES},
        "modes_robuste": dict(Counter(
            prediction.point.source if prediction.point is not None else "abstention"
            for _, _, row in rows for prediction in [row.predictions["robuste"]])),
    }


def select_reference(selection):
    count = sum(actual is not None for _, actual, _ in selection)
    eligible = [name for name in REFERENCES if count and
                own_scores(selection, name)["n"] >= count * GATES["minimum_paires_sur_cibles"]]
    joint = [r for r in selection if r[1] is not None and all(r[2].predictions[name].point for name in eligible)]
    scores = {name: own_scores(joint, name) for name in eligible}
    chosen = min(eligible, key=lambda name: scores[name]["mae"]) if eligible and joint else None
    return chosen, {"eligibles": eligible, "scores_communs": scores, "cibles_recues": count, "intersection": len(joint)}


def rejections(summaries, reference, outages):
    g = GATES
    overall = summaries["reserve"]
    failures = []
    if overall["cibles"] < overall["emissions"] * g["minimum_cibles_sur_grille"]:
        failures.append("disponibilite_des_cibles")
    if reference is None:
        return [*failures, "reference_non_selectionnable"]
    paired = overall["comparaisons_appariees"][reference]
    if not paired["n"] or paired["n"] < overall["cibles"] * g["minimum_paires_sur_cibles"]:
        failures.append("support_apparie")
    coverage = overall["scores"]["robuste"]["couverture"]
    if coverage is None or coverage < g["couverture_intervalle_minimum"]:
        failures.append("couverture")
    if overall["scores"]["robuste"]["intervalle_n"] < overall["cibles"] * g["minimum_paires_sur_cibles"]:
        failures.append("support_intervalles")
    if summaries["pointes"]["comparaisons_appariees"][reference]["n"] < g["minimum_paires_en_pointe"]:
        failures.append("support_pointes")
    rules = [("reserve", "ratio_mae_totale_maximum_exclusif"), ("pointes", "ratio_mae_pointe_maximum"),
             ("atypiques", "ratio_mae_atypique_maximum")]
    if outages:
        rules.append(("pertes", "ratio_mae_perte_maximum"))
    for cohort, limit in rules:
        comparison = summaries[cohort]["comparaisons_appariees"][reference]
        if not comparison["n"]:
            failures.append(f"support_{cohort}")
            continue
        candidate = comparison["robuste"]["mae"]
        bound = comparison["reference"]["mae"] * g[limit]
        if candidate > bound or (cohort == "reserve" and candidate == bound):
            failures.append(f"mae_{cohort}")
    return list(dict.fromkeys(failures))


def serial(emission):
    output = {"emission_utc": emission.issue, "derniere_mesure_utc": emission.latest_observed}
    for method, pred in emission.predictions.items():
        point = pred.point
        output[method] = {
            "mwh": point.value if point is not None else None,
            "mode": point.source if point is not None else "abstention",
            "reception_max_utc": point.latest_input if point is not None else None,
            "basse_mwh": pred.low, "haute_mwh": pred.high,
            "reception_calage_utc": pred.calibration_received,
        }
    return output


def json_line(record):
    return json.dumps(record, default=datetime.isoformat, ensure_ascii=False, allow_nan=False, sort_keys=True) + "\n"


def evaluate_series(base, delayed, outages, journal, case):
    obs = list(observations(base, delayed, outages))
    truth = {stamp: value for stamp, _, value in base}
    deliveries = {row.start: row.received for row in obs}
    reserve_start = next(origins(TEST_START, TEST_STOP, ZONE))
    threshold = percentile([row.value for row in obs
                            if row.start.astimezone(ZONE).year == PLAN["annee_du_seuil_de_pointe"]
                            and row.received <= reserve_start], PLAN["pointe_centile"])
    cohorts = {key: [] for key in ("selection", "reserve", "pointes", "atypiques", "pertes", "reprise", "jours_incomplets")}
    atypical = set(map(date.fromisoformat, PLAN["jours_atypiques"]))
    for emission in forecast(obs, origins(WARMUP, TEST_STOP, ZONE)):
        when = emission.issue
        day = when.astimezone(ZONE).date()
        if day < SELECT_START:
            continue
        actual = truth.get(when)
        if when < reserve_start:
            received = deliveries.get(when)
            if received is None or received > reserve_start:
                actual = None
            cohorts["selection"].append((day, actual, emission))
            continue
        cohorts["reserve"].append((day, actual, emission))
        if actual is not None and threshold is not None and actual >= threshold:
            cohorts["pointes"].append((day, actual, emission))
        if day in atypical:
            cohorts["atypiques"].append((day, actual, emission))
        if outages and any(start <= when < stop for start, stop in LOSSES):
            cohorts["pertes"].append((day, actual, emission))
        if outages and any(stop <= when < stop + 48 * HOUR for _, stop in LOSSES):
            cohorts["reprise"].append((day, actual, emission))
        journal.write(json_line({**case, **serial(emission), "cible_mwh": actual,
                                 "reception_simulee_utc": deliveries.get(when)}))
    missing_days = Counter(day for day, actual, _ in cohorts["reserve"] if actual is None)
    cohorts["jours_incomplets"] = [row for row in cohorts["reserve"] if row[0] in missing_days]
    choice, selection = select_reference(cohorts.pop("selection"))
    summaries = {key: summarize(rows) for key, rows in cohorts.items()}
    timings = {kind: [row.elapsed_ns[kind] for _, _, row in cohorts["reserve"]]
               for kind in ("robuste", "references")}
    timings["recevoir"] = [row.ingestion_ns for _, _, row in cohorts["reserve"]]
    timings["cycle_mesure"] = [row.ingestion_ns + sum(row.elapsed_ns.values()) for _, _, row in cohorts["reserve"]]
    return {"reference": choice, "selection": selection, "seuil_pointe_mwh": threshold,
            "cohortes": summaries, "heures_sans_cible_par_jour": {k.isoformat(): v for k, v in missing_days.items()},
            "temps_ns": {kind: {"p50": percentile(t, 0.50), "p95": percentile(t, 0.95), "max": max(t)}
                         for kind, t in timings.items()},
            "refus": rejections(summaries, choice, outages)}


def prefix_check(base):
    cutoff = next(origins(date(2026, 11, 11), TEST_STOP, ZONE))
    schedule = tuple(when for when in origins(date(2026, 10, 25), TEST_STOP, ZONE) if when <= cutoff)
    original = list(observations(base, delayed=False, outages=False))
    edited = [row if row.received <= cutoff else Observation(row.start, row.received, row.value * 5 + 500)
              for row in original]
    removed = [row for row in original if row.received <= cutoff]
    expected = [serial(row) for row in forecast(original, schedule)]
    return {"emissions": len(schedule), "valeurs_modifiees": len(original) - len(removed),
            "mutation": expected == [serial(row) for row in forecast(edited, schedule)],
            "retrait": expected == [serial(row) for row in forecast(removed, schedule)]}


def run(historical, intermediate, reserve, output):
    historic_hashes = {source["file"]: source["sha256"] for source in SPECS}
    middle_hashes = read_manifest(D03 / "new26.sha256")
    reserve_hashes = read_manifest(reserve / "source.sha256")
    parts = {"historique": (historical, historic_hashes), "intermediaire": (intermediate, middle_hashes),
             "reserve": (reserve, reserve_hashes)}
    combined = {}
    audits = {}
    for label, (directory, checksums) in parts.items():
        series, audits[label] = load_part(directory, PLAN[label], checksums)
        for name, base in series.items():
            combined.setdefault(name, []).extend(base)
    output.mkdir()
    results = {"plan_sha256": digest(PLAN_FILE), "sources": {name: part[1] for name, part in parts.items()},
               "audit": audits, "temoins_negatifs": {}, "scenarios": {}}
    journal = output / "previsions.jsonl.gz"
    with journal.open("wb") as stream, GzipFile(fileobj=stream, filename="", mode="wb", mtime=0) as compressed:
        with TextIOWrapper(compressed, encoding="utf-8", newline="\n") as writer:
            for name, base in combined.items():
                results["temoins_negatifs"][name] = prefix_check(base)
            for scenario, (delayed, outages) in SCENARIOS.items():
                result = results["scenarios"][scenario] = {}
                for name, base in combined.items():
                    result[name] = evaluate_series(base, delayed, outages, writer, {"serie": name, "scenario": scenario})
                    print(f"{scenario} {name} {','.join(result[name]['refus']) or 'réussi'}", flush=True)
    results["journal_sha256"] = digest(journal)
    results["acceptation"] = (all(not row["refus"] for data in results["scenarios"].values() for row in data.values())
                              and all(check["valeurs_modifiees"] and check["mutation"] and check["retrait"]
                                      for check in results["temoins_negatifs"].values()))
    (output / "scores.json").write_text(json.dumps(results, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
                                        encoding="utf-8")
    return 0 if results["acceptation"] else 1
