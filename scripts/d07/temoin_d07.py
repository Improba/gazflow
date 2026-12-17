"""Construit trois entrées locales équivalentes dans un nouveau dossier de test."""

import argparse
from contextlib import closing
import json
from pathlib import Path
import random
import sqlite3

SEED = 7107


def packet(index, point, unit, measured, value, uncertainty, quality="good"):
    return {
        "id": f"evt-{index:03d}", "point": point, "unit": unit,
        "measured_utc_ms": measured, "received_utc_ms": measured + 1000,
        "revision": 1, "quality": quality, "value": value,
        "uncertainty_stddev": uncertainty,
    }


def reference_packets():
    """Cent identifiants, cinq retransmissions et une révision, en désordre."""
    packets = [
        packet(index, "AVAL/Q", "kg/h", index * 1000, 3600.0 + index, 18.0)
        for index in range(1, 95)
    ]
    packets.extend([
        packet(95, "AMONT/P", "bar(a)", 100_000, 50.0, 0.1),
        packet(96, "AVAL/Q", "kg/h", 99_000, 7200.0, 18.0),
        packet(97, "AVAL/T", "degC", 100_000, 20.0, 0.25, "suspect"),
        packet(98, "AVAL/P", "bar(a)", 100_000, None, 0.1, "missing"),
        dict(packet(99, "AVAL/Q", "kg/h", 90_000, 4000.0, 18.0),
             received_utc_ms=171_000, revision=2),
        packet(100, "AVAL/E", "kWh", 161_000, 2.0, 0.1),
    ])
    for original in packets[:5]:
        packets.append(dict(original, received_utc_ms=original["received_utc_ms"] + 3000))
    random.Random(SEED).shuffle(packets)
    return packets


def reference_mapping():
    points = {}
    for raw_id, sensor_id, input_unit, d01_unit in (
        ("AMONT/P", "P_AMONT", "bar(a)", "bar_abs"),
        ("AVAL/Q", "Q_AVAL", "kg/h", "kg_h"),
        ("AVAL/T", "T_LOCALE", "degC", "celsius"),
        ("AVAL/P", "P_ABSENTE", "bar(a)", "bar_abs"),
        ("AVAL/E", "E_NON_RECUE", "kWh", "kwh"),
    ):
        points[raw_id] = {
            "input_unit": input_unit,
            "sensor": {
                "id": sensor_id,
                "location": raw_id.split("/")[0],
                "unit": d01_unit,
                "provenance": {"kind": "synthetic", "generator": "témoin D07", "seed": SEED},
            },
            "max_age_ms": 60_000,
        }
    points["AMONT/P"]["sensor"]["cadence"] = {
        "anchor_utc_ms": 100_000, "step_ms": 1000, "grace_ms": 1000,
    }
    return {
        "schema_version": "gazflow-d07-mapping/v1",
        "archive": {
            "schema_version": "gazflow-measurements/v1",
            "source": "GazFlow, témoin synthétique D07 R13/R15",
            "window_start_utc_ms": 0,
            "window_end_utc_ms": 175_000,
            "replay_end_utc_ms": 180_000,
        },
        "points": points,
    }


def build_inputs(directory):
    directory.mkdir()
    packets = reference_packets()
    (directory / "correspondance.json").write_text(
        json.dumps(reference_mapping(), ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    (directory / "historique.json").write_text(
        json.dumps(packets, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    rows = [json.dumps(packet, ensure_ascii=False) for packet in packets]
    (directory / "telemetrie.jsonl").write_text("\n".join(rows) + "\n", encoding="utf-8")
    with closing(sqlite3.connect(directory / "mesures.sqlite")) as db, db:
        db.execute("CREATE TABLE measurements(sequence INTEGER PRIMARY KEY, payload TEXT NOT NULL)")
        db.executemany("INSERT INTO measurements VALUES (?, ?)", enumerate(rows, start=1))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    build_inputs(parser.parse_args().directory)
