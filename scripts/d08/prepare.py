#!/usr/bin/env python3
"""Prepare a dated plan state from a D04 cycle and the matching D07 replay."""
from argparse import ArgumentParser
from datetime import UTC, datetime, timedelta
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "d07"))
from connecteurs import encoded, parse_json, read_completed_run, write_new


def digest(value):
    return sha256(value).hexdigest()


def read(path):
    data = path.read_bytes()
    value = parse_json(data)
    if not isinstance(value, dict):
        raise ValueError(f"{path.name} doit contenir un objet JSON")
    return value, data


def utc_text(milliseconds):
    epoch = datetime(1970, 1, 1, tzinfo=UTC)
    return (epoch + timedelta(milliseconds=milliseconds)).isoformat(
        timespec="seconds" if milliseconds % 1000 == 0 else "milliseconds"
    ).replace("+00:00", "Z")


def prepare(d04, d07, at_start):
    manifest, _ = read(d04 / "manifest.json")
    report, report_bytes = read(d04 / "cycles" / f"{at_start:016}.json")
    _, network_bytes = read(d04 / "planning-network.json")
    completed = read_completed_run(d07)
    journal, replay = completed.journal, completed.report
    if manifest.get("observations_sha256") != journal["observations_sha256"]:
        raise ValueError("les archives D04 et D07 ne proviennent pas du même rejeu vérifié")
    decision = replay["decision"]["utc_ms"]
    if (type(decision) is not int or replay["checkpoint"]["utc_ms"] != decision
            or report["checkpoint"]["utc_ms"] != at_start
            or replay["checkpoint"]["archive_sha256"] != report["checkpoint"]["archive_sha256"]):
        raise ValueError("les points de reprise D01 ne concordent pas")
    if decision % 1000 != 0 or at_start % 1000 != 0:
        raise ValueError("début de J et décision à la seconde entière requis")
    if (report.get("schema_version") != "gazflow-anticipation/v1" or report.get("issued_utc_ms") != at_start
            or report.get("pressure_freshness") != "fresh" or report.get("confidence") not in {"eligible", "degraded"}
            or report.get("state_valid_at_processing") is not True or not report.get("planning_state")):
        raise ValueError("état D04 absent, périmé ou non exploitable au début de J")
    estimate = report["estimate"]
    state = report["planning_state"]
    validity = report["valid_through_utc_ms"]
    pressure_age = estimate["pressure_age_ms"]
    if (type(pressure_age) is not int or pressure_age < 0 or type(validity) is not int
            or not at_start <= report["processed_at_utc_ms"] <= decision <= validity
            or pressure_age + decision - at_start > 60000):
        raise ValueError("état D04 périmé ou publié après la décision D07")
    if (estimate["utc_ms"] != at_start or state["initial"]["method"] != "supplied"
            or state["network_sha256"] != digest(network_bytes.removesuffix(b"\n"))):
        raise ValueError("état exporté et réseau D04 incohérents")
    return {
        "schema_version": "gazflow-plan-initial/d08-v1",
        "source": "Estimation D04 sur le rejeu hors ligne D07",
        "network_sha256": state["network_sha256"],
        "time_utc": utc_text(at_start),
        "initial": state["initial"],
        "model": state["model"],
        "estimation": {
            "decision_utc": utc_text(decision),
            "processed_utc": utc_text(report["processed_at_utc_ms"]),
            "valid_through_utc": utc_text(validity),
            "pressure_age_ms": pressure_age,
            "confidence": report["confidence"],
            "d04_cycle_sha256": digest(report_bytes),
            "d07_journal_sha256": completed.journal_sha256,
            "d07_replay_sha256": journal["replay_sha256"],
            "observations_sha256": journal["observations_sha256"],
        },
    }


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("d04", type=Path, help="répertoire du journal anticipate_d04")
    parser.add_argument("d07", type=Path, help="répertoire d’un rejeu D07 complet")
    parser.add_argument("output", type=Path, help="nouveau fichier JSON au format D08")
    parser.add_argument("--start-ms", type=int, required=True, help="début physique de J en millisecondes UTC")
    args = parser.parse_args()
    try:
        write_new(args.output, encoded(prepare(args.d04, args.d07, args.start_ms)))
    except (OSError, ValueError, KeyError, TypeError, OverflowError) as error:
        parser.exit(2, f"{error}\n")


if __name__ == "__main__":
    main()
