#!/usr/bin/env python3
"""Rapprochement local des valeurs transcrites lors d’une passation GasLib-40."""

import argparse
import csv
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import sys
from zipfile import BadZipFile

from alterer import read_archive


VARIANTS = {"nominal": "nominal", "peak": "pointe", "outage": "indisponibilite"}
RUN = r"transient-[a-f0-9]{32}"
NODE = "sink_12"
STATUS = {
    "converged": "Terminée",
    "not_converged": "Interrompue · non convergée",
    "ill_posed": "Interrompue · problème mal posé",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sealed_file(folder, stem, suffix):
    require(isinstance(stem, str) and re.fullmatch(r"[a-f0-9]{64}", stem), "Empreinte invalide")
    raw = (folder / (stem + suffix)).read_bytes()
    require(sha256(raw).hexdigest() == stem, f"Empreinte erronée pour le fichier {suffix}")
    return raw


def archive_parts(raw):
    return {key.removesuffix(".json"): json.loads(value)
            for key, value in read_archive(raw).items() if key != "manifest.json"}


def result(raw, *, replay=False):
    export = json.loads(raw)
    expected_network = r"replay-network-[a-f0-9]{32}" if replay else r"GasLib-40"
    require((export["schema_version"], export["kind"]) == ("gazflow-export/v2", "transient")
            and re.fullmatch(expected_network, export["network_id"]), "Export différent de l’étude demandée")
    run = export["result"]
    require(re.fullmatch(RUN, run["run_id"]) and run["status"] in STATUS, "Exécution incohérente")
    require((run["units"]["pressure"], run["units"]["pressure_basis"]) == ("Pa", "absolute"),
            "Unités de pression incompatibles")
    return run


def output_times(run):
    return [step["time_s"] for step in run["accepted_steps"]]


def reference(consignes, report_path, control_path, archives, revision):
    report_bytes = report_path.read_bytes()
    report = json.loads(report_bytes)
    control = json.loads(control_path.read_bytes())
    pack_hash = sha256(consignes.read_bytes()).hexdigest()
    network = control["network_sha256"]
    require(control["status"] == "passed" and control["checked_steps"] == 864,
            "Contrôle des trois journées du 40 incomplet ou refusé")
    require(report["schema_version"] == "gazflow-f1-report/v1", "Rapport de version inattendue")
    require(report["file_sha256"] == control["file_sha256"] == pack_hash, "Consignes incompatibles")
    require(control["report_sha256"] == sha256(report_bytes).hexdigest()
            and control["browser_sha256"] == report["log_sha256"]["browser"],
            "Rapport et contrôle d’archives issus de campagnes différentes")
    cases = [row for row in report["studies"] if row["network"] == "GasLib-40"]
    by_variant = {row["variant"]: row for row in cases}
    require(len(cases) == len(VARIANTS) and by_variant.keys() == VARIANTS.keys(),
            "Il faut une référence unique pour chaque variante")
    runs, parts, previous_ids = {}, {}, set()
    for key, name in VARIANTS.items():
        browser = by_variant[key]["browser"]
        corroborated = control["studies"][key]
        require(browser["variant"] == corroborated["variant"] == key
                and browser["network"] == corroborated["network"] == "GasLib-40"
                and browser["file_sha256"] == pack_hash and browser["terminal_matches"] is True
                and not (by_variant[key]["differences"] or by_variant[key]["reference_issues"] or browser["issues"]),
                f"{name} : variante ou résultat non confirmé")
        require(browser["run"] == corroborated["run"] and browser["network_sha256"] == network
                and browser["zip_sha256"] == corroborated["zip_sha256"], f"{name} : références divergentes")
        parts[name] = archive_parts(sealed_file(archives, browser["zip_sha256"], ".zip"))
        require(parts[name]["engine"]["revision"] == revision, f"{name} : révision du moteur différente")
        run = result(sealed_file(archives, corroborated["export_sha256"], ".json"))
        stamp = run["model_stamp"]
        require((run["run_id"], run["status"], stamp["network_sha256"], stamp["boundaries_sha256"])
                == (browser["run"], browser["status"], network, corroborated["boundaries_sha256"]),
                f"{name} : export différent de l’exécution archivée")
        calendar = parts[name]["calendar"]
        accepted = calendar["accepted_times_s"]
        times = output_times(run)
        require(run["status"] == calendar["status"]
                and run.get("reason") == calendar.get("reason")
                and times == parts[name]["publication"]["times_s"] == sorted(set(times))
                and times == accepted == list(range(300, 86401, 300))
                and run["accepted_step_count"] == browser["steps"] == len(accepted) == 288
                and run["last_accepted_time_s"] == browser["time_s"] == accepted[-1] == 86400,
                f"{name} : calendrier ou état différents")
        ids = {browser[k] for k in ("run", "replayId", "coldId")}
        require(len(ids) == 3 and all(re.fullmatch(RUN, item) for item in ids)
                and not ids & previous_ids, "Identifiants d’origine ambigus")
        previous_ids.update(ids)
        runs[name] = run
    require(all(value["engine"] == parts["nominal"]["engine"] for value in parts.values()),
            "Moteurs différents entre les variantes d’origine")
    a, b = parts["nominal"], parts["pointe"]
    same_grid = (a["calendar"]["output_times_s"] == b["calendar"]["output_times_s"]
                 and a["calendar"]["accepted_times_s"] == b["calendar"]["accepted_times_s"]
                 and a["publication"]["output_mode"] == b["publication"]["output_mode"]
                 and a["publication"]["times_s"] == b["publication"]["times_s"])
    return runs, network, pack_hash, previous_ids, same_grid


def comparison(reference_run, variant_run):
    def pressures(run):
        return {step["time_s"]: step["pressure_pa_abs"][NODE] for step in run["accepted_steps"]
                if NODE in step["pressure_pa_abs"]}

    left = pressures(reference_run)
    right = pressures(variant_run)
    times = sorted(left.keys() & right.keys())
    worst = max(times, key=lambda t: abs(right[t] - left[t]), default=None)
    return {
        "comparaison_points": len(times),
        "comparaison_ecart_pa": abs(right[worst] - left[worst]) if worst is not None else None,
        "comparaison_temps_s": worst,
    }


def replay_differences(original, replay):
    fields = ("units", "model_stamp", "status", "reason", "summary", "initial_equilibrium",
              "output_mode", "accepted_step_count", "last_accepted_time_s", "accepted_steps")
    return [key for key in fields if replay.get(key) != original.get(key)]


def replay_checks(runs, previous_ids, folder):
    seen = previous_ids.copy()
    ids, mismatches = {}, []
    for name, original in runs.items():
        replay = result((folder / f"{name}.json").read_bytes(), replay=True)
        run_id = replay["run_id"]
        if run_id in seen:
            mismatches.append(f"{name} : identifiant de rejeu réutilisé")
        seen.add(run_id)
        ids[f"{name}_rejeu"] = run_id
        mismatches.extend(f"{name} : {key} diffère dans l’export du rejeu"
                          for key in replay_differences(original, replay))
    return ids, mismatches


def expected_answers(runs, network, pack_hash):
    expected = {"revision_reseau": network, "empreinte_consignes": pack_hash}
    for name, run in runs.items():
        steps = run["accepted_steps"]
        expected.update({
            f"{name}_source": run["run_id"],
            f"{name}_etat": STATUS[run["status"]],
            f"{name}_pas": run["accepted_step_count"],
            f"{name}_temps_s": run["last_accepted_time_s"],
            f"{name}_stock_kg": steps[-1]["linepack_kg"] if steps else None,
        })
    expected.update(comparison(runs["nominal"], runs["pointe"]))
    accepted = (runs["pointe"].get("summary") or {}).get("accepted", {})
    pressure = accepted.get("node_pressure_pa_abs", {})
    minimum = pressure.get("min") or {}
    expected.update({
        "pointe_min_pa": minimum.get("value"),
        "pointe_min_noeud": minimum.get("location", {}).get("node"),
        "pointe_min_temps_s": minimum.get("time_s"),
        "pointe_couverture_complete": pressure.get("coverage", {}).get("complete"),
    })
    return expected


def matches(text, expected, decimal):
    if expected is None:
        return text.casefold() == "indisponible"
    if isinstance(expected, str):
        return text == expected
    try:
        number = float("".join(text.split()).replace(",", "."))
        return math.isfinite(number) and abs(number - expected) <= (0.000501 if decimal else 0)
    except ValueError:
        return False


def check_answers(path, expected):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.reader(stream, delimiter=";")
        require(next(reader, None) == ["repere", "valeur"], "En-tête de transcription inattendu")
        rows = list(reader)
    require(all(len(row) == 2 for row in rows), "Ligne de transcription invalide")
    entries = dict(rows)
    require(len(entries) == len(rows) and entries.keys() <= expected.keys(),
            "Repère inconnu ou répété dans les réponses")
    missing, mismatches = [], []
    for key, target in expected.items():
        answer = entries.get(key, "").strip()
        if not answer:
            missing.append(key)
        elif not matches(answer, target, key.endswith("_kg") or key.endswith("_pa")):
            mismatches.append(key)
    return missing, mismatches


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("consignes", "rapport", "controle", "archives", "rejeux"):
        parser.add_argument(f"--{flag}", type=Path, required=True)
    parser.add_argument("--revision", help="SHA de livraison complet, à omettre pour le pilote")
    parser.add_argument("reponses", type=Path)
    args = parser.parse_args(argv)
    try:
        require(args.revision is None or re.fullmatch(r"[a-f0-9]{40}", args.revision),
                "Révision de livraison invalide")
        runs, network, pack, previous_ids, same_grid = reference(
            args.consignes, args.rapport, args.controle, args.archives, args.revision,
        )
        print("Référence : pilote sans SHA Git" if args.revision is None else f"Référence : {args.revision}")
        print("Calendriers nominal et pointe identiques" if same_grid
              else "Calendriers différents : comparaison limitée aux instants publiés communs")
        expected = expected_answers(runs, network, pack)
        replay_ids, replay_mismatches = replay_checks(runs, previous_ids, args.rejeux)
        expected.update(replay_ids)
        missing, mismatches = check_answers(args.reponses, expected)
    except (OSError, ValueError, KeyError, TypeError, AttributeError, BadZipFile) as exc:
        print(f"Pièces absentes ou incohérentes : {exc}", file=sys.stderr)
        return 2
    for name, details in (("Réponse manquante", missing), ("Valeur en écart", mismatches),
                          ("Rejeu en écart", replay_mismatches)):
        for detail in details:
            print(f"{name} : {detail}")
    if missing:
        return 2
    if mismatches or replay_mismatches:
        return 1
    print("Valeurs transcrites et exports de rejeu concordants")
    return 0


if __name__ == "__main__":
    sys.exit(main())
