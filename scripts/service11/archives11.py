#!/usr/bin/env python3
"""Vérifie le lien entre la campagne et les trois archives à reprendre."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import sys
from zipfile import BadZipFile


SCRIPTS = Path(__file__).resolve().parents[1]
PACK_SHA = "ece6218a420d164acaf025060afb0b9894f64961a3cc57b76d4084f8b65a76b9"
SCHEMA = "gazflow-active-day/v3"
VARIANTS = ("nominal", "peak", "outage")
NETWORK = "GasLib-11"
SHA = re.compile(r"[a-f0-9]{64}")
archive_parts = runpy.run_path(str(SCRIPTS / "validate-demo-studies.py"))["archive_parts"]


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def verify(raw, expected, detail):
    require(isinstance(expected, str) and SHA.fullmatch(expected) is not None, f"{detail} : empreinte invalide")
    require(sha256(raw).hexdigest() == expected, f"{detail} : empreinte différente")
    return raw


def variants(rows, detail):
    found = {row["variant"]: row for row in rows}
    require(len(rows) == len(VARIANTS) and found.keys() == set(VARIANTS),
            f"{detail} : trois variantes distinctes sont requises")
    return found


def index(pack_path, browser_log, folder):
    pack = json.loads(verify(pack_path.read_bytes(), PACK_SHA, "Fichier de consignes"))
    require(pack["schema_version"] == SCHEMA, "Version de campagne inattendue")
    studies = variants(pack["studies"], "Fichier de consignes")
    lines = browser_log.read_text(encoding="utf-8").splitlines()
    require([line for line in lines if line.startswith("F1-COMPLETE ")] == [f"F1-COMPLETE {PACK_SHA}"],
            "Dernier marqueur de la campagne navigateur absent ou incohérent")
    source = variants([json.loads(line) for line in lines if line.startswith("{") and '"zip_sha256"' in line],
                      "Exécutions navigateur")
    exports = variants([json.loads(line.removeprefix("F1-EXPORT ")) for line in lines
                        if line.startswith("F1-EXPORT ")], "Exports JSON")
    ids, zip_hashes, report_hashes = set(), set(), set()
    for kind in VARIANTS:
        row, event, study = source[kind], exports[kind], studies[kind]
        found_ids = {row["run"], row["replayId"], row["coldId"]}
        require(len(found_ids) == 3 and not found_ids & ids
                and all(isinstance(item, str) and item for item in found_ids), f"{kind} : identifiants de rejeu ambigus")
        ids.update(found_ids)
        require(row["network"] == event["network"] == NETWORK and row["file_sha256"] == PACK_SHA
                and row["schema_version"] == SCHEMA and row["candidate_id"] == study["candidate_id"]
                and row["network_sha256"] == study["network_sha256"] and row["run"] == event["run"]
                and row["zip_sha256"] == event["zip_sha256"], f"{kind} : campagne ou exécution incompatible")
        zip_hash, report_hash = row["zip_sha256"], event["export_sha256"]
        require(all(isinstance(value, str) and SHA.fullmatch(value) for value in (zip_hash, report_hash))
                and zip_hash not in zip_hashes and report_hash not in report_hashes,
                f"{kind} : empreinte ZIP ou export invalide ou dupliquée")
        zip_hashes.add(zip_hash)
        report_hashes.add(report_hash)
        parts = archive_parts(verify((folder / f"{zip_hash}.zip").read_bytes(), zip_hash, f"ZIP {kind}"))
        request = json.loads(parts["scenario.json"])["request"]
        require(request["boundary_profiles"].get("station_speed_per_s")
                == study["boundary_profiles"].get("station_speed_per_s"),
                f"{kind} : profil de vitesse archivé incompatible")
        saved = json.loads(verify((folder / f"{report_hash}.json").read_bytes(), report_hash, f"Export {kind}"))
        result = saved["result"]
        require(saved["network_id"] == NETWORK and saved["kind"] == "transient" and result["run_id"] == row["run"]
                and result["model_stamp"]["network_sha256"] == study["network_sha256"],
                f"{kind} : export étranger à l’étude")
        calendar = json.loads(parts["calendar.json"])
        times = [step["time_s"] for step in result["accepted_steps"]]
        require(row["terminal_matches"] is True and row["equilibrium"] is True
                and row["status"] == result["status"] == calendar["status"] == "converged"
                and row["steps"] == result["accepted_step_count"] == len(times) >= 288
                and row["time_s"] == result["last_accepted_time_s"] == times[-1] == pack["duration_s"]
                and times == calendar["accepted_times_s"] == json.loads(parts["publication.json"])["times_s"],
                f"{kind} : calendrier ou terminal différent")
    return [f"{source[kind]['zip_sha256']} {kind} 11 0" for kind in VARIANTS]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pack", type=Path)
    parser.add_argument("browser_log", type=Path)
    parser.add_argument("archives", type=Path)
    args = parser.parse_args()
    try:
        print("\n".join(index(args.pack, args.browser_log, args.archives)))
    except (OSError, ValueError, TypeError, KeyError, IndexError, AttributeError, BadZipFile) as exc:
        print(f"Preuves B14-SERVICE incohérentes : {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
