"""Frozen D03-26 inputs. No network, no parameter selection, no data substitution."""
import csv
from collections import Counter
from datetime import date, datetime, timedelta
import json
from math import ceil, isclose
from pathlib import Path
import re
from zoneinfo import ZoneInfo

from evaluate import (SPEC, digest, hourly_columns, load_source, numeric,
                      origins, row_slots)

ROOT = SPEC.parents[2]
ZONE = ZoneInfo("Europe/Paris")
PLAN = json.loads((SPEC / "plan26.json").read_text())
OLD = json.loads((SPEC / "evaluation-plan.json").read_text())
SOURCES = json.loads((SPEC / "sources.json").read_text())["files"]
SEED = date.fromisoformat(PLAN["calibration_start_local"])
START, STOP = map(date.fromisoformat, PLAN["holdout_local"])
METHOD = PLAN["point_from_2024_main"]
LOCK = SPEC / "freeze26.sha256"


def verify(path, root, names=None):
    hashes = {}
    for line in path.read_text().splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  ([A-Za-z0-9_./-]+)", line)
        if not match:
            raise ValueError("Format SHA-256 invalide")
        value, name = match.groups()
        if name in hashes or name.startswith("/") or ".." in Path(name).parts:
            raise ValueError("Chemin absent, dupliqué ou non relatif")
        hashes[name] = value
    if not hashes or (names is not None and set(hashes) != set(names)):
        raise ValueError("Manifeste incomplet ou inattendu")
    for name, value in hashes.items():
        if digest(root / name) != value:
            raise ValueError(f"Empreinte invalide pour {name}")
    return hashes


def load_new(path, spec):
    """Use only the available definitive hours, never a partial regional sum."""
    anchor = spec["row_start_hour"]
    members = {series: [tuple(m) if isinstance(m, list) else m for m in targets]
               for series, targets in spec["targets"].items()}
    wanted = {key for group in members.values() for key in group}
    regional = any(isinstance(key, tuple) for key in wanted)
    rows, counts = {}, Counter()
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream, delimiter=";")
        fields = reader.fieldnames or []
        required = {"date", "operateur", "statut", "conso_journaliere_mwh_pcs_0degc"}
        if regional:
            required.add("code_region")
        if len(set(fields)) != len(fields) or not required.issubset(fields):
            raise ValueError("Colonnes absentes ou dupliquées")
        cols = hourly_columns(fields)
        for row in reader:
            if None in row or None in row.values():
                raise ValueError("Ligne CSV de taille inattendue")
            day = date.fromisoformat(row["date"])
            if not START <= day < STOP:
                raise ValueError("Date de ligne hors extraction 2026")
            counts["input_rows"] += 1
            if row["statut"] != "Définitif":
                counts["excluded_nondefinitive"] += 1
                continue
            key = (row["operateur"], row["code_region"]) if regional else row["operateur"]
            if key not in wanted:
                counts["unrelated_rows"] += 1
                continue
            if (day, key) in rows:
                raise ValueError("Ligne définitive en double")
            if row.get("date_heure"):
                stamp = datetime.fromisoformat(row["date_heure"])
                if stamp.utcoffset() is None or stamp.astimezone(ZONE).replace(tzinfo=None) != datetime(
                        day.year, day.month, day.day, anchor):
                    raise ValueError("Ancre horaire incompatible")
            if row_slots(day, anchor, ZONE) is None:
                rows[day, key] = None
                counts["transition_rows"] += 1
                continue
            values = [numeric(v) if (v := row[cols[(anchor + i) % 24]].strip()) else None
                      for i in range(24)]
            if None in values:
                counts["incomplete_rows"] += 1
            else:
                total = numeric(row["conso_journaliere_mwh_pcs_0degc"])
                if not isclose(sum(values), total, rel_tol=0.005, abs_tol=1.0):
                    raise ValueError("Somme journalière incompatible")
                counts["checked_totals"] += 1
            rows[day, key] = values
    panel = {}
    for series, keys in members.items():
        base, audit = [], Counter()
        for i in range((STOP - START).days):
            day = START + timedelta(days=i)
            slots = row_slots(day, anchor, ZONE)
            if slots is None:
                audit["excluded_civil_transition_rows"] += 1
                continue
            parts = [rows.get((day, key)) for key in keys]
            if None in parts:
                audit["absent_or_nondefinitive_rows"] += 1
                continue
            times, end = slots
            hours = 0
            for index, stamp in enumerate(times):
                if stamp.astimezone(ZONE).date() >= STOP:
                    continue
                values = [part[index] for part in parts]
                if None in values:
                    audit["missing_member_hours"] += 1
                    continue
                base.append((stamp, end, sum(values)))
                hours += 1
            audit["complete_rows" if hours == 24 else "partial_or_truncated_rows"] += 1
        panel[series] = base, dict(audit)
    return panel, dict(counts)


def inputs(history, new, manifest):
    if history.resolve() == new.resolve():
        raise ValueError("Deux répertoires distincts requis")
    verify(LOCK, ROOT)
    names = [entry["file"] for entry in SOURCES]
    frozen = verify(manifest, new, names)
    stamps = {"freeze_sha256": digest(LOCK), "historical_input_sha256": {},
              "new_input_sha256": frozen, "files": {}, "series": {}}
    combined = {}
    for spec in SOURCES:
        name = spec["file"]
        if digest(history / name) != spec["sha256"]:
            raise ValueError(f"Export historique différent, {name}")
        stamps["historical_input_sha256"][name] = spec["sha256"]
        old, _ = load_source(history / name, spec, ZONE, OLD)
        fresh, stamps["files"][name] = load_new(new / name, spec)
        for series in spec["targets"]:
            combined[series] = old[series][0] + fresh[series][0]
            stamps["series"][series] = fresh[series][1]
        if digest(new / name) != frozen[name] or digest(history / name) != spec["sha256"]:
            raise ValueError("Export modifié pendant la lecture")
    if set(combined) != set(METHOD):
        raise ValueError("Séries différentes du plan")
    return combined, stamps


def peak(obs):
    cutoff = next(origins(SEED, START, ZONE))
    values = sorted(r.value for r in obs if r.start.astimezone(ZONE).year == 2024
                    and r.received <= cutoff)
    if not values:
        raise ValueError("Pointes indéterminées, sélection absente")
    return values[ceil(.95 * len(values)) - 1]
