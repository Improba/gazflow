"""Cross-check completed F1 browser sessions against two independent invocations of B14."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from check_active_day import ACTIVE, VARIANTS, compare, finite, matrix, read_log, reasons


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def digest(value):
    return isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value)


def reconcile(payload, first, second, events):
    pack = json.loads(payload)
    schema = pack["schema_version"]
    require(pack["duration_s"] == 86400 and schema in
            ("gazflow-active-day/v1", "gazflow-active-day/v2"), "Format du fichier de journées")
    fingerprint = sha256(payload).hexdigest()
    studies = matrix(pack["studies"])
    compare(matrix(first), matrix(second))
    expected = {f"GasLib-{n}" for n in ACTIVE}
    by_day, by_network = {}, {}
    hot_ids, cold_ids, archives = set(), set(), set()
    for event in events:
        network = event["network"]
        require(network in expected and event["file_sha256"] == fingerprint
                and event["schema_version"] == schema, "Réseau ou fichier de journées inattendu")
        if "studies_ms" in event:
            require(network not in by_network, "Temps total dupliqué")
            by_network[network] = event
            continue
        key = network, event["variant"]
        require(key not in by_day and key[1] in VARIANTS, "Variante inconnue ou dupliquée")
        for field in ("run", "replayId", "coldId"):
            ids = cold_ids if field == "coldId" else hot_ids
            value = event.get(field)
            require(isinstance(value, str) and value.strip() and value not in ids,
                    f"Identifiant de calcul ou de rejeu invalide sur {key}")
            ids.add(value)
        require(digest(event["zip_sha256"]) and event["zip_sha256"] not in archives,
                f"Dossier manquant ou répété sur {key}")
        archives.add(event["zip_sha256"])
        require(isinstance(event["issues"], list) and all(isinstance(s, str) for s in event["issues"]),
                "Liste des constats absente")
        require(all(finite(event[k]) and event[k] >= 0 for k in ("elapsed_ms", "second_ms")),
                f"Mesure de temps invalide sur {key}")
        by_day[key] = event

    require(set(by_network) == expected and len(by_day) == len(studies), "Parcours incomplet")
    result, totals = [], []
    for case, study in zip(matrix(first), studies, strict=True):
        network = f"GasLib-{case['size']}"
        key = network, case["variant"]
        event = by_day[key]
        require(digest(study["network_sha256"]) and event["network_sha256"] == study["network_sha256"],
                f"Révision du réseau incompatible sur {key}")
        if schema.endswith("/v2"):
            require(case["candidate_id"] == study["candidate_id"] == event["candidate_id"],
                    f"Réglage différent sur {key}")
        differences = []
        if event.get("terminal_matches") is not True:
            differences.append("Flux terminal et export")
        if "error" in case:
            if event["steps"] != 0 or event["status"] not in ("ill_posed", "not_converged"):
                differences.append("Préparation")
        else:
            require(case["stamp"]["network_sha256"] == study["network_sha256"],
                    f"Révision du banc incompatible sur {key}")
            balance = case["balance"]
            if event["steps"] != balance["accepted_steps"] or event["time_s"] != balance["last_accepted_time_s"]:
                differences.append("Pas ou horizon")
            if event.get("equilibrium") is not case["outcome"].get("initial_equilibrium"):
                differences.append("Équilibre")
            if (event["status"] == "converged") != ("error" not in case["outcome"]):
                differences.append("Statut")
            stock = case["final_kg"]
            if stock is not None and (not finite(event.get("linepack_kg"))
                    or abs(event["linepack_kg"] - stock) > 1e-7 + 1e-10 * case["initial_kg"]):
                differences.append("Dernier stock")
        result.append(dict(network=network, variant=case["variant"], browser=event,
                           reference_issues=reasons(case), differences=differences))
    for network in sorted(expected, key=lambda s: int(s.split("-")[1])):
        days = [by_day[network, variant] for variant in VARIANTS]
        total = by_network[network]
        elapsed = total["studies_ms"]
        require(finite(elapsed) and elapsed >= sum(d["elapsed_ms"] for d in days),
                f"Durée cumulée incohérente sur {network}")
        timing = elapsed <= 360000 and all(
            d["status"] == "converged" and d["time_s"] == 86400
            and d["elapsed_ms"] <= 60000 and d["second_ms"] <= 60000 for d in days)
        require(timing is total["within_budget"] and total["flagged"] == sum(bool(d["issues"]) for d in days),
                f"Synthèse incompatible avec les mesures sur {network}")
        totals.append(total)
    timings = all(t["within_budget"] for t in totals)
    physics = all(not r["reference_issues"] and not r["browser"]["issues"] for r in result)
    matches = all(not r["differences"] for r in result)
    return dict(schema_version="gazflow-f1-report/v1", file_sha256=fingerprint, studies=result, networks=totals,
                timing_passed=timings, physical_passed=physics, agrees_with_reference=matches,
                all_checks_passed=timings and physics and matches)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("pack", "reference", "replay", "browser"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    try:
        payload = args.pack.read_bytes()
        reader = read_log
        if json.loads(payload)["schema_version"] == "gazflow-active-day/v2":
            from check_calibrated import checked_rows, trials
            def reader(path):
                return checked_rows(trials([path]))
        events = []
        lines = args.browser.read_text(encoding="utf-8").splitlines()
        end = "F1-COMPLETE " + sha256(payload).hexdigest()
        require(lines.count(end) == 1, "Fin de recette absente ou répétée")
        for i, line in enumerate(lines):
            if line.startswith('{"schema_version":"gazflow-active-day/'):
                require(i < lines.index(end), "Mesure postérieure à la fin de la recette")
                events.append(json.loads(line))
        report = reconcile(payload, list(reader(args.reference)), list(reader(args.replay)), events)
        report["log_sha256"] = {name: sha256(getattr(args, name).read_bytes()).hexdigest()
                                for name in ("reference", "replay", "browser")}
        print(json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False))
        return 0 if report["all_checks_passed"] else 1
    except (ValueError, TypeError, KeyError, OSError, AttributeError) as error:
        print(f"Preuve F1 invalide ({error})", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
