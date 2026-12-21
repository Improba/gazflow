#!/usr/bin/env python3
"""Audit hors ligne de la disponibilité des bilans R14 sur les reçus de relève."""

import argparse
from collections import Counter
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone
import json
import math
from pathlib import Path
import re
import sys


MINUTE = 60_000
GRACE = 5_000
CAPACITY = 3  # gazflow-study/src/surveillance.rs, FIFO avant acquittement
SCHEMA = "gazflow-shift-result/v1"
SECTIONS = ("up", "down")
PORTS = ("entry", "middle", "exit")
CHECKS = ("consistent", "unavailable", "conflict", "missing_meter")
EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)
RESULT_SUFFIX = ".result.json"
TARGET_FAULTS = ("late", "reset", "outage")
PAIRED_FAULTS = ("entry", "middle", "exit", "multiple", "shared", *TARGET_FAULTS)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"clé JSON dupliquée {key!r}")
        result[key] = value
    return result


def finite_number(value):
    require(type(value) in (int, float), "nombre attendu")
    try:
        require(math.isfinite(value), "nombre non fini")
    except OverflowError as error:
        raise ValueError("nombre hors domaine du bilan") from error
    return value


def parse_float(value):
    return finite_number(float(value))


def object_value(value):
    require(type(value) is dict, "objet attendu")
    return value


def nonnegative_integer(value):
    require(type(value) is int and value >= 0, "entier positif ou nul attendu")
    return value


def timestamp(value):
    require(type(value) is int and -(2**63) <= value < 2**63,
            "horodatage entier en millisecondes attendu")
    return value


def utc(value):
    if value is None:
        return None
    return (EPOCH + timedelta(milliseconds=value)).isoformat(
        timespec="milliseconds"
    ).replace("+00:00", "Z")


def fingerprint(value):
    require(type(value) is str and re.fullmatch(r"[a-f0-9]{64}", value),
            "empreinte SHA-256 invalide")
    return value


@dataclass(frozen=True)
class Receipt:
    issued: int
    received: int
    unobservable: frozenset
    register_checks: dict
    assessment: dict

    @property
    def delay(self):
        return self.received - self.issued


@dataclass(frozen=True)
class Shift:
    first: int | None
    cycles: int
    pending: int
    complete: bool
    receipts: tuple


def read_receipt(row, index):
    row = object_value(row)
    issued = timestamp(row["issued_utc_ms"])
    received = timestamp(row["received_utc_ms"])
    require(received >= issued + GRACE, "réception antérieure à la clôture des mesures")
    record_hash = fingerprint(row["record_sha256"])
    assessment = object_value(row["assessment"])
    require(timestamp(assessment["utc_ms"]) == issued, "heure du diagnostic incohérente")
    missing = assessment["unobservable_sections"]
    require(type(missing) is list and all(section in SECTIONS for section in missing),
            "liste de tronçons non observables invalide")
    unobservable = frozenset(missing)
    require(len(unobservable) == len(missing), "tronçon non observable dupliqué")
    balances = object_value(assessment["balances"])
    require(unobservable == set(SECTIONS).difference(balances)
            and set(balances).issubset(SECTIONS), "complément des bilans incohérent")
    require(index > 0 or not balances, "bilan présent sur la clôture d’amorçage")

    for name, balance in balances.items():
        balance = object_value(balance)
        residual = finite_number(balance["residual_kg_s"])
        half_width = finite_number(balance["half_width_kg_s"])
        require(half_width >= 0 and math.isfinite(abs(residual) + half_width + 0.30),
                f"bilan hors domaine pour {name}")

    checks = object_value(row.get("register_checks", {}))
    require(all(port in PORTS and status in CHECKS for port, status in checks.items()),
            "contrôle d’index inconnu")
    return Receipt(issued, received, unobservable, checks, assessment), record_hash


def read_shift(path, first=None):
    try:
        data = object_value(json.loads(path.read_text(encoding="utf-8"),
                                       object_pairs_hook=unique_object,
                                       parse_float=parse_float, parse_constant=parse_float))
        require(data["schema"] == SCHEMA, "schéma de relève incompatible")
        for key in ("input_sha256", "head_sha256"):
            fingerprint(data[key])
        committed = nonnegative_integer(data["committed_actions"])
        restored = nonnegative_integer(data["restored_actions"])
        cycles = nonnegative_integer(data["cycles"])
        pending = nonnegative_integer(data["pending_acknowledgements"])
        complete = data["schedule_complete"]
        rows = data["receipts"]
        require(type(complete) is bool and type(rows) is list, "résumé de relève invalide")
        require(restored <= committed <= 6_000 and (not complete or committed > 0)
                and cycles + len(rows) <= committed, "totaux d’actions incohérents")
        require(pending <= min(CAPACITY, cycles) and len(rows) <= cycles
                and len(rows) - (cycles - pending) in (0, 1),
                "totaux de cycles, reçus et acquittements incohérents")
        if first is not None:
            timestamp(first)

        receipts = []
        seen_hashes = set()
        for index, row in enumerate(rows):
            try:
                receipt, record_hash = read_receipt(row, index)
                require(record_hash not in seen_hashes, "empreinte de reçu dupliquée")
                if first is None:
                    first = receipt.issued
                require(receipt.issued == first + index * MINUTE, "grille FIFO de clôtures rompue")
                require(not receipts or receipt.received >= receipts[-1].received,
                        "ordre des premières réceptions incohérent")
                require(not receipts or receipt.register_checks.keys() == receipts[0].register_checks.keys(),
                        "ensemble des points de comptage modifié")
                receipts.append(receipt)
                seen_hashes.add(record_hash)
            except (KeyError, ValueError) as error:
                raise ValueError(f"reçu {index + 1}, {error}") from error

        return Shift(first, cycles, pending, complete, tuple(receipts))
    except (OSError, KeyError, ValueError) as error:
        raise ValueError(f"{path}, {error}") from error


def interval(first, minutes):
    end = first + minutes * MINUTE if first is not None else None
    return {"premiere_cloture_utc": utc(first), "fin_exclue_utc": utc(end), "minutes": minutes}


def receipt_windows(receipts):
    """Fenêtres consécutives dans un sous-ensemble déjà ordonné des clôtures."""
    windows = []
    current = []
    for receipt in receipts:
        if current and receipt.issued != current[-1].issued + MINUTE:
            windows.append(current)
            current = []
        current.append(receipt)
    if current:
        windows.append(current)
    return [
        {
            **interval(window[0].issued, len(window)),
            "premier_recu_utc": utc(window[0].received),
            "retard_premier_recu_ms": window[0].delay,
            "retard_max_ms": max(receipt.delay for receipt in window),
        }
        for window in windows
    ]


def sections_in_order(sections):
    return [section for section in SECTIONS if section in sections]


def availability(shift):
    received = len(shift.receipts)
    missing = shift.cycles - received
    startup = shift.receipts[:1]
    later = shift.receipts[1:]
    late = [receipt for receipt in shift.receipts if receipt.delay > MINUTE]
    return {
        "chronologie_complete": shift.complete,
        "premiere_cloture_utc": utc(shift.first),
        "cycles_commis": shift.cycles,
        "cycles_recus": received,
        "acquittements_en_attente": shift.pending,
        "amorcage": {
            "premier_recu_utc": utc(startup[0].received) if startup else None,
            "troncons_non_observables": sections_in_order(startup[0].unobservable) if startup else None,
        } if shift.cycles else None,
        "cycles_sans_recu": missing,
        "fenetre_sans_recu": interval(
            shift.first + received * MINUTE if shift.first is not None else None, missing
        ) if missing else None,
        "cycles_recus_apres_60s": len(late),
        "fenetres_recues_apres_60s": receipt_windows(late),
        "troncons": {
            section: {
                "minutes_observables": sum(section not in receipt.unobservable for receipt in later),
                "minutes_non_observables_hors_amorcage": sum(
                    section in receipt.unobservable for receipt in later
                ),
                "fenetres_non_observables_hors_amorcage": receipt_windows(
                    receipt for receipt in later if section in receipt.unobservable
                ),
            }
            for section in SECTIONS
        },
        "controles_index": {
            port: dict(sorted(Counter(
                receipt.register_checks[port]
                for receipt in shift.receipts if port in receipt.register_checks
            ).items()))
            for port in PORTS
        },
    }


def campaign_scenarios():
    cases = {
        f"{seed}-{fault}-{mode}": (
            fault, mode, ((3 + seed, 5 + seed, "up"), (9 + seed, 11 + seed, "down"))
        )
        for seed in range(2) for fault in PAIRED_FAULTS
        for mode in ("meters", "registers")
    }
    for mode in ("common", "late", "missing"):
        cases[mode] = (mode, "complement", ((1, 3, "down"), (6, 8, "down")))
    return cases


def has_loss_alarm(receipt):
    alarms = receipt.assessment["alarms"]
    require(type(alarms) is list, "liste d’alarmes attendue")
    kinds = [object_value(alarm)["kind"] for alarm in alarms]
    require(all(kind in ("simulated_loss", "instrument_drift", "unavailable") for kind in kinds)
            and len(kinds) == len(set(kinds)), "type d’alarme invalide ou dupliqué")
    return "simulated_loss" in kinds


def score(shift, episodes):
    loss_alarms = [has_loss_alarm(receipt) for receipt in shift.receipts]
    episode_minutes = set()
    scored = []
    for start, end, section in episodes:
        episode_minutes.update(range(start, end + 1))
        matching = [
            receipt for receipt in shift.receipts[start:end + 1]
            if section in receipt.unobservable
        ]
        first = matching[0] if matching else None
        closed = shift.receipts[start].issued
        scored.append({
            "troncon": section,
            "debut_physique_utc": utc(closed - MINUTE),
            "premiere_cloture_utc": utc(closed),
            "derniere_cloture_utc": utc(shift.receipts[end].issued),
            "perte_manquee": not any(loss_alarms[start:end + 1]),
            "minutes_non_observables": len(matching),
            "premier_signal": {
                "cloture_utc": utc(first.issued),
                "premier_recu_utc": utc(first.received),
                "delai_depuis_debut_ms": first.received - closed + MINUTE,
                "delai_depuis_premiere_cloture_ms": first.received - closed,
                "recu_avant_ou_a_la_fin_physique": first.received <= shift.receipts[end].issued,
                "controles_index": first.register_checks,
            } if first else None,
        })
    negative = {
        index: sections_in_order(receipt.unobservable)
        for index, receipt in enumerate(shift.receipts)
        if index != 0 and index not in episode_minutes
    }
    return {
        "episodes": scored,
        "minutes_sans_perte_hors_amorcage": len(negative),
        "minutes_sans_perte_signalees": [
            {
                "cloture_utc": utc(shift.receipts[index].issued),
                "troncons": sections,
                "controles_index": shift.receipts[index].register_checks,
            }
            for index, sections in negative.items() if sections
        ],
    }


def episode_totals(episodes):
    missed = [episode for episode in episodes if episode["perte_manquee"]]
    signals = [episode["premier_signal"] for episode in missed if episode["premier_signal"]]
    return {
        "episodes": len(episodes),
        "pertes_manquees": len(missed),
        "pertes_manquees_couvertes": len(signals),
        "signaux_recus_avant_ou_a_la_fin_physique": sum(
            signal["recu_avant_ou_a_la_fin_physique"] for signal in signals
        ),
        "delais_depuis_debut_ms": sorted(signal["delai_depuis_debut_ms"] for signal in signals),
        "delais_depuis_premiere_cloture_ms": sorted(
            signal["delai_depuis_premiere_cloture_ms"] for signal in signals
        ),
    }


def score_totals(scores):
    episodes = [episode for item in scores for episode in item["episodes"]]
    negative = [minute for item in scores for minute in item["minutes_sans_perte_signalees"]]
    denominators = sum(item["minutes_sans_perte_hors_amorcage"] for item in scores)
    return {
        "essais": len(scores),
        **episode_totals(episodes),
        "minutes_sans_perte_hors_amorcage": denominators,
        "minutes_sans_perte_signalees": len(negative),
        "par_troncon": {
            section: {
                **episode_totals([episode for episode in episodes if episode["troncon"] == section]),
                "minutes_sans_perte_hors_amorcage": denominators,
                "minutes_sans_perte_signalees": sum(section in minute["troncons"] for minute in negative),
            }
            for section in SECTIONS
        },
    }


def campaign(folder):
    scenarios = campaign_scenarios()
    files = {path.name.removesuffix(RESULT_SUFFIX): path for path in folder.glob(f"*{RESULT_SUFFIX}")}
    missing = sorted(scenarios.keys() - files.keys())
    extra = sorted(files.keys() - scenarios.keys())
    require(not missing and not extra,
            f"campagne incomplète ou inattendue, manquants {missing}, en trop {extra}")
    shifts = {}
    diagnostics = {}
    for name in sorted(scenarios):
        shift = read_shift(files[name])
        require(shift.complete and shift.cycles == len(shift.receipts) == 20 and shift.pending == 0,
                f"rejeu complet de vingt reçus attendu pour {name}")
        shifts[name] = shift
        diagnostics[name] = availability(shift)

    scores = {}
    for name, shift in shifts.items():
        try:
            scores[name] = score(shift, scenarios[name][2])
        except (KeyError, ValueError) as error:
            raise ValueError(f"{files[name]}, {error}") from error
    target = {
        name: scores[name] for name, (fault, mode, _) in scenarios.items()
        if fault in TARGET_FAULTS and mode == "registers"
    }
    return {
        "campagne": score_totals(list(scores.values())),
        "campagne_disponibilite": {
            "cycles_commis": sum(item["cycles_commis"] for item in diagnostics.values()),
            "cycles_recus": sum(item["cycles_recus"] for item in diagnostics.values()),
            "cycles_sans_recu": sum(item["cycles_sans_recu"] for item in diagnostics.values()),
            "cycles_recus_apres_60s": sum(item["cycles_recus_apres_60s"] for item in diagnostics.values()),
            "troncons": {
                section: {
                    "minutes_amorcage": len(shifts),
                    "minutes_non_observables_hors_amorcage": sum(
                        item["troncons"][section]["minutes_non_observables_hors_amorcage"]
                        for item in diagnostics.values()
                    ),
                }
                for section in SECTIONS
            },
        },
        "cibles_avec_index": score_totals(list(target.values())),
        "cibles_avec_index_par_defaut": {
            fault: score_totals([item for name, item in target.items() if scenarios[name][0] == fault])
            for fault in TARGET_FAULTS
        },
        "cibles_sans_index": score_totals([
            scores[name] for name, (fault, mode, _) in scenarios.items()
            if fault in TARGET_FAULTS and mode == "meters"
        ]),
        "essais_cibles": target,
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    report = commands.add_parser("rapport", help="diagnostiquer un résultat de replay-shift")
    report.add_argument("fichier", type=Path)
    report.add_argument("--premiere-cloture-ms", type=int, help="origine UTC si aucun reçu")
    batch = commands.add_parser("campagne", help="noter et agréger les 35 résultats de la campagne 45")
    batch.add_argument("dossier", type=Path)
    args = parser.parse_args(argv)
    try:
        if args.command == "rapport":
            result = availability(read_shift(args.fichier, args.premiere_cloture_ms))
        else:
            result = campaign(args.dossier)
        print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False, sort_keys=True))
    except (ValueError, OverflowError) as error:
        print(f"Audit refusé. {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
