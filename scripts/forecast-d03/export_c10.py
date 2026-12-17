#!/usr/bin/env python3
"""Export an offline, fixed-issuance D03 forecast for a C10 plan."""
import argparse
from datetime import UTC, datetime, timedelta
import json
from math import fsum, isfinite
from pathlib import Path
import re
from zoneinfo import ZoneInfo

from evaluate import SCENARIOS, SPEC, digest, load_source, observations
from forecast import HOUR, METHODS, Settings, walk_forward


def utc_text(instant):
    return instant.astimezone(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def utc_hour(raw):
    try:
        instant = datetime.strptime(raw, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=UTC)
    except ValueError as failure:
        raise argparse.ArgumentTypeError("instant UTC requis, par exemple 2025-02-01T05:00:00Z") from failure
    if instant.minute or instant.second or utc_text(instant) != raw:
        raise argparse.ArgumentTypeError("instant UTC canonique aligné sur l’heure requis")
    return instant


def fixed_slots(rows, issued, start, end, zone, settings, method):
    """Keep inputs frozen at issuance while evaluating each target with the D03 rules."""
    known = [row for row in rows if row.received <= issued]
    if not known:
        raise ValueError("aucune observation disponible à l’émission")
    if method not in METHODS:
        raise ValueError(f"méthode D03 inconnue : {method}")
    hours = int((end - start) // HOUR)
    if issued > start or hours not in range(46, 51) or start + hours * HOUR != end:
        raise ValueError("prévoir deux jours physiques entiers depuis une émission au plus tard au début de J")
    first_issue = min(row.start for row in known)
    origins = (first_issue + offset * HOUR for offset in range(int((end - first_issue) // HOUR)))
    output = []
    for period in walk_forward(known, origins, zone, settings):
        prediction = period[method]
        if prediction.target < start:
            continue
        estimate = prediction.estimate
        if estimate is None:
            raise ValueError(f"{method} indisponible sur {utc_text(prediction.target)}")
        if estimate.latest_input > issued:
            raise RuntimeError("entrée postérieure à l’instant d’émission")
        output.append({
            "start_utc": utc_text(prediction.target),
            "prediction_mwh_pcs_0c": estimate.value,
            "last_input_receipt_utc": utc_text(estimate.latest_input),
        })
    if len(output) != hours or output[0]["start_utc"] != utc_text(start):
        raise ValueError("créneaux incomplets ou hors grille")
    return output


def node_forecasts(mappings, series, issued, start, end, zone, settings):
    result = {}
    shares = {}
    forecasts = {}
    for node, name, method, raw_fraction, raw_pcs in mappings:
        if not node or node in result:
            raise ValueError(f"nœud vide ou dupliqué : {node}")
        if name not in series:
            raise ValueError(f"série D03 inconnue : {name}")
        fraction, pcs = float(raw_fraction), float(raw_pcs)
        if not 0 < fraction <= 1 or not isfinite(pcs) or pcs <= 0:
            raise ValueError(f"part de série ou PCS invalide : {node}")
        shares.setdefault(name, []).append(fraction)
        if fsum(shares[name]) > 1:
            raise ValueError(f"les affectations de {name} dépassent 100 %")
        key = name, method
        if key not in forecasts:
            forecasts[key] = fixed_slots(series[name], issued, start, end, zone, settings, method)
        result[node] = {"series": name, "method": method, "allocation_fraction": fraction,
                        "pcs_0c_mj_per_kg": pcs, "slots": forecasts[key]}
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path, help="répertoire des exports ODRÉ figés")
    parser.add_argument("output", type=Path, help="nouveau fichier JSON à importer dans le plan")
    parser.add_argument("--id", required=True)
    parser.add_argument("--network-sha256", required=True)
    parser.add_argument("--issue", type=utc_hour, required=True)
    parser.add_argument("--start", type=utc_hour, required=True)
    parser.add_argument("--end", type=utc_hour, required=True)
    parser.add_argument("--availability", choices=SCENARIOS, default="main")
    parser.add_argument("--map", dest="mappings", nargs=5, action="append", required=True,
                        metavar=("NŒUD", "SÉRIE", "MÉTHODE", "PART", "PCS_MJ_KG"))
    args = parser.parse_args()
    try:
        if not re.fullmatch(r"[a-zA-Z0-9._-]{1,48}", args.id) or not re.fullmatch(r"[a-f0-9]{64}", args.network_sha256):
            raise ValueError("identifiant court ou empreinte réseau SHA-256 invalide")
        manifest_path = SPEC / "sources.json"
        plan_path = SPEC / "evaluation-plan.json"
        manifest = json.loads(manifest_path.read_text())
        plan = json.loads(plan_path.read_text())
        zone = ZoneInfo(plan["calendar_zone"])
        if args.issue < datetime.fromisoformat(plan["holdout"][0]).replace(tzinfo=zone).astimezone(UTC):
            raise ValueError("utiliser un instant d’émission postérieur à la période de sélection D03")
        if args.issue > args.start or args.end - args.issue > timedelta(hours=72):
            raise ValueError("délai entre émission et fin du plan supérieur à 72 h ou démarrage antérieur à l’émission")
        settings = Settings(**{
            key: plan["calendar_residual"].get(key, plan["intervals"].get(key))
            for key in Settings.__dataclass_fields__
        })
        requested = {name for _, name, *_ in args.mappings}
        series = {}
        for spec in manifest["files"]:
            if not requested.intersection(spec["targets"]):
                continue
            path = args.data / spec["file"]
            if digest(path) != spec["sha256"]:
                raise ValueError(f"empreinte non conforme : {path.name}")
            panel, _ = load_source(path, spec, zone, plan)
            for name in requested.intersection(panel):
                series[name] = observations(panel[name][0], args.availability)
        nodes = node_forecasts(args.mappings, series, args.issue, args.start, args.end, zone, settings)
        result = {
            "schema_version": "gazflow-plan-forecast/d03-v1",
            "id": args.id,
            "network_sha256": args.network_sha256,
            "source": f"D03 ODRÉ, scénario {args.availability}, manifeste {digest(manifest_path)}, protocole {digest(plan_path)}",
            "issued_at_utc": utc_text(args.issue),
            "nodes": nodes,
        }
        with args.output.open("x", encoding="utf-8") as output:
            json.dump(result, output, ensure_ascii=False, indent=2, allow_nan=False)
            output.write("\n")
    except (OSError, ValueError) as failure:
        parser.exit(2, f"{failure}\n")


if __name__ == "__main__":
    main()
