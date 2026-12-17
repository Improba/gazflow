"""Compare les heures et jours publiés du corpus ODRÉ figé, sans conversion physique."""

import argparse
import csv
from datetime import date, datetime, time, timedelta, timezone
from decimal import Decimal, DecimalException
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import sys
from zoneinfo import ZoneInfo

from comptage import CountingError, load

UNIT = "MWh PCS (0 °C)"
HOUR_FORMAT = {"distribution": "{:02d}_00", "centrales": "{:02d}_00_00"}


def compare(raw_csv, manifest):
    fingerprint = sha256(raw_csv).hexdigest()
    if manifest["fichiers_sha256"]["profils.csv"] != fingerprint:
        raise CountingError("empreinte de l’extrait ODRÉ différente du manifeste")
    units = manifest["unites"]
    if units["energie_horaire"] != UNIT or units["energie_journaliere"] != UNIT:
        raise CountingError("bases incompatibles pour les agrégats ODRÉ")
    rows = {name: [] for name in manifest["profils"]}
    for row in csv.DictReader(StringIO(raw_csv.decode("utf-8"))):
        rows[row["cas"]].append(row)
    zone = ZoneInfo(manifest["fuseau_source"])
    profiles = {}
    for name, metadata in manifest["profils"].items():
        series, source_date = metadata["serie"], metadata["date_source"]
        source = manifest["sources"][series]
        hour = source["heure_initiale"]
        local = datetime.combine(date.fromisoformat(source_date), time(hour), zone)
        start, end = local.astimezone(timezone.utc), (local + timedelta(days=1)).astimezone(timezone.utc)
        if end - start != timedelta(days=1) or len(rows[name]) != 24:
            raise CountingError(f"couverture ODRÉ différente de 24 heures ({name})")
        values, daily = [], set()
        for index, row in enumerate(rows[name]):
            hour_label = HOUR_FORMAT[series].format((hour + index) % 24)
            if (row["serie"] != series or row["date_source"] != source_date or row["operateur"] != source["operateur"]
                    or row["colonne_horaire"] != hour_label or row["t_s"] != str(3600 * index)):
                raise CountingError(f"grille ou périmètre ODRÉ incohérent ({name})")
            value, total = Decimal(row["energie_horaire_mwh_pcs"]), Decimal(row["total_jour_publie_mwh_pcs"])
            if not all(number.is_finite() and number >= 0 for number in (value, total)):
                raise CountingError(f"valeur ODRÉ hors domaine ({name})")
            values.append(value)
            daily.add(total)
        if len(daily) != 1:
            raise CountingError(f"plusieurs totaux journaliers ODRÉ ({name})")
        total, = daily
        hourly = sum(values)
        profiles[name] = {"dataset": source["dataset"], "operator": source["operateur"],
                          "date_source": source_date, "start_utc": start.isoformat(), "end_utc": end.isoformat(),
                          "extraction_date": source["date_extraction"], "source_sha256": source["sha256"],
                          "hour_count": len(values), "hour_sum_mwh": str(hourly), "published_day_mwh": str(total),
                          "delta_sum_minus_day_mwh": str(hourly - total)}
    return {"unit": UNIT, "csv_sha256": fingerprint, "profiles": profiles}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path, help="dossier versionné contenant profils.csv et manifest.json")
    args = parser.parse_args()
    try:
        manifest = (args.corpus / "manifest.json").read_bytes()
        result = compare((args.corpus / "profils.csv").read_bytes(), load(manifest))
        result["manifest_sha256"] = sha256(manifest).hexdigest()
        print(json.dumps(result, ensure_ascii=False, sort_keys=True))
    except (OSError, ValueError, DecimalException, KeyError) as error:
        print(f"Rapprochement ODRÉ : {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
