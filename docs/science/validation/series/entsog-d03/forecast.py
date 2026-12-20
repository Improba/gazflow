#!/usr/bin/env python3
"""Rejeu d'une prévision de flux journalier confirmé, en Python standard."""

import argparse
import hashlib
import json
import math
import sys
from dataclasses import dataclass
from datetime import date, datetime, time, timedelta, timezone
from pathlib import Path
from statistics import median
from zoneinfo import ZoneInfo

ZONE = ZoneInfo("Europe/Amsterdam")
UTC = timezone.utc
POINTS = {"ITP-00038": "Hilvarenbeek", "ITP-00259": "Zevenaar"}
METHODS = ("persistance", "semaine_precedente", "mediane_calendaire")
WARMUP = date(2022, 12, 1)
CALIBRATION = date(2023, 1, 1)
TEST = date(2024, 1, 1)
END = date(2025, 1, 1)
ONE_DAY = timedelta(days=1)


@dataclass(frozen=True)
class Observation:
    value: float
    updated: datetime
    end: datetime

    @property
    def available(self):
        return max(self.updated, self.end)


def days(start, end):
    return (start + timedelta(days=offset) for offset in range((end - start).days))


def emission(day):
    return datetime.combine(day, time(6), ZONE).astimezone(UTC)


def instant(value):
    parsed = datetime.fromisoformat(value)
    if parsed.utcoffset() is None:
        raise ValueError(f"Horodatage sans décalage {value!r}")
    return parsed.astimezone(UTC)


def read_export(raw, start, end):
    document = json.loads(raw)
    rows = document["operationaldatas"]
    meta = document["meta"]
    if not isinstance(rows, list) or not rows or meta["count"] != len(rows):
        raise ValueError("Export ENTSOG vide ou incohérent")
    if meta["offset"] != 0 or len(rows) >= meta["limit"]:
        raise ValueError("Export ENTSOG paginé")

    observations = {point: {} for point in POINTS}
    seen = set()
    for row in rows:
        point = row["pointKey"]
        if (
            point not in POINTS
            or row["operatorKey"] != "NL-TSO-0001"
            or row["directionKey"] != "exit"
            or row["dataSet"] != 1
            or row["indicator"] != "Physical Flow"
            or row["periodType"] != "day"
            or row["unit"] != "kWh/d"
            or row["isArchived"] is not False
        ):
            raise ValueError(f"Identité, unité ou archivage inattendu pour {point}")
        begins = instant(row["periodFrom"])
        ends = instant(row["periodTo"])
        day = begins.astimezone(ZONE).date()
        if not (start <= day < end and begins == emission(day) and ends == emission(day + ONE_DAY)):
            raise ValueError(f"Journée gazière invalide pour {point} le {day}")
        if (point, day) in seen:
            raise ValueError(f"Journée dupliquée pour {point} le {day}")
        seen.add((point, day))
        value = row["value"]
        if row["flowStatus"] != "Confirmed" or row["isNA"] or value is None:
            continue
        if type(value) not in (int, float) or not math.isfinite(value) or value < 0:
            raise ValueError(f"Valeur confirmée invalide pour {point} le {day}")
        observations[point][day] = Observation(value, instant(row["lastUpdateDateTime"]), ends)

    discarded = {point: sum(p == point for p, _ in seen) - len(observations[point]) for point in POINTS}
    return observations, discarded


def forecast(history, day):
    issue = emission(day)
    visible = {}
    for lag in range(1, 29):
        observation = history.get(day - timedelta(days=lag))
        if observation is not None and observation.available <= issue:
            visible[lag] = observation.value
    previous = next((visible[lag] for lag in range(1, 15) if lag in visible), None)
    same_weekdays = [visible[lag] for lag in (7, 14, 21, 28) if lag in visible]
    return dict(zip(METHODS, (
        previous,
        visible.get(7),
        median(same_weekdays) if len(same_weekdays) >= 2 else None,
    )))


def compare(history, start, end):
    available = dict.fromkeys(METHODS, 0)
    common = []
    for day in days(start, end):
        predictions = forecast(history, day)
        for method, value in predictions.items():
            available[method] += value is not None
        if day in history and all(value is not None for value in predictions.values()):
            common.append((day, history[day].value, predictions))
    return available, common


def residuals(common, method):
    return [predictions[method] - target for _, target, predictions in common]


def calibrate(observations):
    out = {}
    for point, history in observations.items():
        available, common = compare(history, CALIBRATION, TEST)
        if len(common) < 30:
            raise ValueError(f"Moins de 30 jours communs de calibration pour {point}")
        rank = (9 * (len(common) + 1) + 9) // 10
        targets = sorted(obs.value for day, obs in history.items() if CALIBRATION <= day < TEST)
        out[point] = {
            "jours_communs": len(common),
            "jours_disponibles_par_methode": available,
            "sans_cible": (TEST - CALIBRATION).days - len(targets),
            "seuil_pointe_kwh_j": targets[(9 * len(targets) + 9) // 10 - 1],
            "demi_largeurs_kwh_j": {
                method: sorted(map(abs, residuals(common, method)))[rank - 1] for method in METHODS
            },
        }
    return out


def metrics(common, widths):
    out = {}
    for method in METHODS:
        errors = residuals(common, method)
        width = widths[method]
        count = len(errors)
        covered = sum(abs(error) <= width for error in errors)
        out[method] = {
            "mae_kwh_j": math.fsum(map(abs, errors)) / count if count else None,
            "biais_kwh_j": math.fsum(errors) / count if count else None,
            "demi_largeur_kwh_j": width,
            "jours_couverts": covered,
            "couverture": covered / count if count else None,
        }
    return {"jours": len(common), "methodes": out}


def score(calibration, observed, prepared):
    out = {}
    for point in POINTS:
        targets = observed[point]
        history = calibration[point] | targets
        available, common = compare(history, TEST, END)
        widths = prepared[point]["demi_largeurs_kwh_j"]
        peak = prepared[point]["seuil_pointe_kwh_j"]
        overall = metrics(common, widths)
        candidate = overall["methodes"]["mediane_calendaire"]
        delays = sorted((obs.available - obs.end).total_seconds() / 3600 for obs in targets.values())
        criteria = {
            "au_moins_90_pct_jours_communs": 10 * len(common) >= 9 * (END - TEST).days,
            "mae_inferieure_aux_deux_references": bool(common) and all(
                candidate["mae_kwh_j"] < overall["methodes"][method]["mae_kwh_j"]
                for method in METHODS[:2]
            ),
            "couverture_mediane_au_moins_90_pct": bool(common) and (
                10 * candidate["jours_couverts"] >= 9 * len(common)
            ),
        }
        out[point] = {
            "nom": POINTS[point],
            "jours_attendus": (END - TEST).days,
            "sans_cible": (END - TEST).days - len(targets),
            "jours_disponibles_par_methode": available,
            "delai_disponibilite_h": {
                "min": delays[0] if delays else None,
                "mediane": median(delays) if delays else None,
                "p95": delays[(95 * len(delays) + 99) // 100 - 1] if delays else None,
                "max": delays[-1] if delays else None,
            },
            "jours_dst_heures": {
                day.isoformat(): int((obs.end - emission(day)).total_seconds() // 3600)
                for day, obs in sorted(targets.items()) if obs.end - emission(day) != ONE_DAY
            },
            "ensemble": overall,
            "pointes": metrics([row for row in common if row[1] >= peak], widths),
            "week_ends": metrics([row for row in common if row[0].weekday() >= 5], widths),
            "criteres": criteria,
            "satisfait": all(criteria.values()),
        }
    return out


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def prepare(raw):
    calibration, discarded = read_export(raw, WARMUP, TEST)
    return calibration, {
        "sha256_protocole": sha(Path(__file__).with_name("protocole.md").read_bytes()),
        "sha256_lecteur": sha(Path(__file__).read_bytes()),
        "sha256_export_calibration": sha(raw),
        "lignes_non_retenues": discarded,
        "calibration": calibrate(calibration),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    calibration = commands.add_parser("calibrer")
    calibration.add_argument("calibration", type=Path)
    evaluation = commands.add_parser("noter")
    evaluation.add_argument("calibration", type=Path)
    evaluation.add_argument("scelle", type=Path)
    evaluation.add_argument("test", type=Path)
    args = parser.parse_args()

    try:
        history, seal = prepare(args.calibration.read_bytes())
        if args.action == "calibrer":
            result = seal
            code = 0
        else:
            if json.loads(args.scelle.read_bytes()) != seal:
                raise ValueError("Scellé différent avant ouverture de l'export cible")
            raw = args.test.read_bytes()
            targets, discarded = read_export(raw, TEST, END)
            scores = score(history, targets, seal["calibration"])
            result = {
                "scelle": seal,
                "sha256_export_test": sha(raw),
                "lignes_non_retenues": discarded,
                "test": scores,
            }
            code = 0 if all(point["satisfait"] for point in scores.values()) else 1
        print(json.dumps(result, indent=2, ensure_ascii=False, sort_keys=True, allow_nan=False))
        return code
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f"Refus : {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
